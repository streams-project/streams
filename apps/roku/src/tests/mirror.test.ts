// The Browse row on a right to left page, placed and pressed. Needs no SDK and no Roku.
//
// Until 2026-12-27 the open row kept its card at the left edge in Arabic and multiplied the steps of
// the tiles still to come by -1 from a left to right start, so the third tile and every one after it
// was drawn on top of the open card (evidence/dec26/other-platforms/after/after-browse-row-fhd-ar.png),
// while the turned remote moved the focus the other way. These cases fail against that drawing.

import { readFileSync } from "node:fs";
import { join } from "node:path";

import type { Section, Tile } from "../contract";
import { PageFocus } from "../focus";
import { pressWord } from "../keys";
import {
  AHEAD,
  CARD_WIDE,
  NEXT_POSTERS,
  PAGE_EDGE,
  RANK_GAP,
  RANK_ROOM,
  RANKED_GUTTER,
  RANKED_LEAD,
  RANKED_STEP,
  SCREEN_WIDE,
  STEP,
  STORY_WIDE,
  TILE_WIDE,
  across,
  alongLine,
  lineStart,
  nextRowPlaces,
  openRowPlaces,
} from "../numbers";

function row(count: number): Section[] {
  const tiles: Tile[] = Array.from({ length: count }, (_unused, at) => ({
    name: `t${at}`,
    title: `movie:${at}` as const,
  }));
  return [{ id: "r0", kind: "row", title: "row", tiles }];
}

describe("turning a place", () => {
  it("leaves a left to right place alone", () => {
    expect(across(72, 904, false)).toBe(72);
  });

  it("puts a right to left place the same distance from the right edge", () => {
    expect(across(72, 904, true)).toBe(SCREEN_WIDE - 72 - 904);
    expect(across(30, 760, true, 1776)).toBe(1776 - 30 - 760);
  });

  it("keeps words to the start of the line", () => {
    expect(lineStart(false)).toBe("left");
    expect(lineStart(true)).toBe("right");
  });

  it("lays a line of words from the right in reading order", () => {
    // Three words 50, 30 and 20 wide with a gap of 10: the line is 120 wide.
    expect(alongLine([0, 60, 100], [50, 30, 20], 120, false)).toEqual([0, 60, 100]);
    expect(alongLine([0, 60, 100], [50, 30, 20], 120, true)).toEqual([70, 30, 0]);
  });
});

describe("the sign-in page", () => {
  // The pairing code was drawn over the code box in Arabic, and the letters kept the left edge while
  // the remote's Left and Right were turned.
  it("places every column through across, so that a right to left page turns all of them", () => {
    for (const file of ["SignIn.tsx", "PairingQr.tsx"]) {
      const source = readFileSync(join(__dirname, "../screens", file), "utf8");
      const starts = [...source.matchAll(/translation=\{\[([^,(\]]+)[,(]/g)].map((one) => one[1]!.trim());
      const bare = starts.filter((one) => {
        if (one === "across" || one === "props.x" || one.startsWith("run.")) return false;
        const at = Number(one);
        // A nudge inside its own box, or something in the middle of the page: the heading, the
        // switch between the phone and the remote, and the line of help.
        return !(Math.abs(at) <= 40 || [1000, 488, 1400].some((wide) => at === (SCREEN_WIDE - wide) / 2));
      });
      expect({ file, bare }).toEqual({ file, bare: [] });
    }
  });
});

describe("the open row, left to right", () => {
  it("keeps the Kotlin's places", () => {
    const places = openRowPlaces(5, 1, false);
    expect(places.card).toBe(PAGE_EDGE);
    expect(places.behind).toEqual({ index: 0, x: -264 });
    expect(places.ahead[0]).toEqual({ index: 2, x: PAGE_EDGE + CARD_WIDE + 19 });
    expect(places.ahead[1]!.x - places.ahead[0]!.x).toBe(STEP);
    expect(places.words.side).toBe("left");
    expect(places.story).toBe(PAGE_EDGE);
  });

  it("caps ahead tiles at AHEAD so long rows never mount off-screen posters", () => {
    const places = openRowPlaces(25, 0, false);
    expect(places.ahead).toHaveLength(AHEAD);
    expect(places.ahead.map((one) => one.index)).toEqual([1, 2, 3, 4, 5]);
  });
});

describe("the open row, right to left", () => {
  const ltr = openRowPlaces(6, 2, false);
  const rtl = openRowPlaces(6, 2, true);

  it("puts the open card at the right page edge", () => {
    expect(rtl.card + CARD_WIDE).toBe(SCREEN_WIDE - PAGE_EDGE);
  });

  it("runs the tiles still to come leftwards from the card, a step apart", () => {
    expect(rtl.ahead.map((one) => one.index)).toEqual([3, 4, 5]);
    expect(rtl.ahead[0]!.x + TILE_WIDE).toBeLessThan(rtl.card);
    for (let i = 1; i < rtl.ahead.length; i++) {
      expect(rtl.ahead[i - 1]!.x - rtl.ahead[i]!.x).toBe(STEP);
    }
  });

  it("never draws a tile over the open card", () => {
    for (let count = 1; count <= 12; count++) {
      for (let at = 0; at < count; at++) {
        const places = openRowPlaces(count, at, true);
        for (const one of places.ahead) {
          expect(one.x + TILE_WIDE <= places.card || one.x >= places.card + CARD_WIDE).toBe(true);
        }
        if (places.behind !== null) expect(places.behind.x).toBeGreaterThan(places.card + CARD_WIDE);
      }
    }
  });

  it("hangs the tile just passed off the right edge, as far as the left to right one hangs off the left", () => {
    expect(rtl.behind!.index).toBe(1);
    expect(rtl.behind!.x + TILE_WIDE - SCREEN_WIDE).toBe(-ltr.behind!.x);
  });

  it("is the left to right row turned about the middle of the screen", () => {
    expect(rtl.card).toBe(SCREEN_WIDE - ltr.card - CARD_WIDE);
    rtl.ahead.forEach((one, i) => expect(one.x).toBe(SCREEN_WIDE - ltr.ahead[i]!.x - TILE_WIDE));
    expect(rtl.story).toBe(SCREEN_WIDE - PAGE_EDGE - STORY_WIDE);
    expect(rtl.words).toEqual({ x: PAGE_EDGE, wide: SCREEN_WIDE - PAGE_EDGE * 2, side: "right" });
  });
});

describe("the remote on a right to left row", () => {
  it("moves the focus onto the tile drawn on the left when Left is pressed", () => {
    const focus = new PageFocus(row(6), 4, 0, false);
    const before = openRowPlaces(6, focus.column, true);
    const leftward = before.ahead[0]!;
    expect(leftward.x).toBeLessThan(before.card);
    expect(focus.press(pressWord("left", true)!)).toBe(true);
    expect(focus.column).toBe(leftward.index);
    // And the card it left now hangs off the right edge, where Right brings it back from.
    const after = openRowPlaces(6, focus.column, true);
    expect(after.behind!.index).toBe(0);
    expect(after.behind!.x).toBeGreaterThan(after.card);
    expect(focus.press(pressWord("right", true)!)).toBe(true);
    expect(focus.column).toBe(0);
  });
});

describe("the next row", () => {
  it("starts at the page edge left to right and at the right page edge right to left", () => {
    const ltr = nextRowPlaces(10, 2, NEXT_POSTERS, false);
    const rtl = nextRowPlaces(10, 2, NEXT_POSTERS, true);
    expect(ltr.tiles[0]).toEqual({ index: 2, x: PAGE_EDGE });
    expect(rtl.tiles[0]).toEqual({ index: 2, x: SCREEN_WIDE - PAGE_EDGE - TILE_WIDE });
    expect(rtl.tiles[1]!.x).toBe(rtl.tiles[0]!.x - STEP);
    expect(rtl.behind).toEqual({ index: 1, x: SCREEN_WIDE - (PAGE_EDGE - STEP) - TILE_WIDE });
    expect(rtl.tiles.length).toBe(Math.min(NEXT_POSTERS, 8));
  });
});

describe("the ranked (Top 10) row, left to right and right to left", () => {
  it("keeps the outlined numeral clear before every tile in LTR and mirrored after the card in RTL", () => {
    const ltr = openRowPlaces(10, 2, false, true);
    const rtl = openRowPlaces(10, 2, true, true);
    expect(ltr.card).toBe(RANKED_LEAD);
    expect(ltr.cardRankX).toBe(RANKED_LEAD - RANK_GAP - RANK_ROOM);
    expect(ltr.card - (ltr.cardRankX! + RANK_ROOM)).toBe(RANK_GAP);
    expect(ltr.ahead[0]!.x).toBe(RANKED_LEAD + CARD_WIDE + RANKED_GUTTER);
    expect(ltr.ahead[1]!.x - ltr.ahead[0]!.x).toBe(RANKED_STEP);
    expect(ltr.ahead[0]!.x - (ltr.ahead[0]!.rankX! + RANK_ROOM)).toBe(RANK_GAP);

    // Mirror symmetry: RTL places turn every box about SCREEN_WIDE / 2
    expect(rtl.card).toBe(SCREEN_WIDE - ltr.card - CARD_WIDE);
    expect(rtl.cardRankX).toBe(SCREEN_WIDE - ltr.cardRankX! - RANK_ROOM);
    // In RTL the numeral sits to the RIGHT of the card with RANK_GAP separation
    expect(rtl.cardRankX! - (rtl.card + CARD_WIDE)).toBe(RANK_GAP);
    for (let i = 0; i < rtl.ahead.length; i++) {
      expect(rtl.ahead[i]!.x).toBe(SCREEN_WIDE - ltr.ahead[i]!.x - TILE_WIDE);
      expect(rtl.ahead[i]!.rankX).toBe(SCREEN_WIDE - ltr.ahead[i]!.rankX! - RANK_ROOM);
      expect(rtl.ahead[i]!.rankX! - (rtl.ahead[i]!.x + TILE_WIDE)).toBe(RANK_GAP);
    }
  });

  it("places ranked next-row tiles at RANKED_STEP pitch with numerals", () => {
    const ltr = nextRowPlaces(10, 0, NEXT_POSTERS, false, true);
    const rtl = nextRowPlaces(10, 0, NEXT_POSTERS, true, true);
    expect(ltr.tiles[0]!.x).toBe(RANKED_LEAD);
    expect(ltr.tiles[0]!.rankX).toBe(RANKED_LEAD - RANK_GAP - RANK_ROOM);
    expect(ltr.tiles[1]!.x - ltr.tiles[0]!.x).toBe(RANKED_STEP);
    expect(rtl.tiles[0]!.x).toBe(SCREEN_WIDE - RANKED_LEAD - TILE_WIDE);
    expect(rtl.tiles[0]!.rankX).toBe(SCREEN_WIDE - RANKED_LEAD + RANK_GAP);
  });
});
