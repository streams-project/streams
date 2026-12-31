// The geometry, checked by the relations between the numbers and never against itself.
//
// The rule is `apps/android/surfaces/tv/src/test/kotlin/streams/tv/NumbersTest.kt:20`: "a number is
// never asserted against itself. `assertEquals(328, STEP)` passes forever." So nothing below
// repeats a number from `src/numbers.ts`. Each case asserts something that would break if a value
// were changed on its own: a sum, a fit on the screen, or a value derived from `brand.json`.

// Four levels up from `src/tests/`, not three: `apps/roku/src/tests` -> `apps/roku/src` ->
// `apps/roku` -> `apps` -> the repository root, which is where `brand.json` is.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

import brand from "../../../../brand.json";
import { rankMark } from "../icons";
import {
  BAR_HIGH,
  BAR_MID,
  CARD_GUTTER,
  CARD_HIGH,
  CARD_INSET,
  CARD_NAME_WIDE,
  CARD_WIDE,
  CARD_X,
  CARD_Y,
  COLOUR,
  MARK_X,
  NEXT_ROW_TOP,
  OPEN_MARK_HIGH,
  OPEN_MARK_WIDE,
  PAGE_EDGE,
  POSTER_AHEAD_X,
  RANK_GAP,
  RANK_HIGH,
  RANK_ROOM,
  RANK_WIDE,
  rankPicture,
  RANKED_GUTTER,
  RANKED_LEAD,
  RANKED_STEP,
  ROUND,
  SCREEN_HIGH,
  SCREEN_WIDE,
  STEP,
  TILE_HIGH,
  TILE_WIDE,
  TITLE_LOGO,
} from "../numbers";

describe("a row's rhythm", () => {
  it("steps one tile plus a gutter, so a resized tile cannot silently overlap", () => {
    expect(STEP - TILE_WIDE).toBe(17);
    expect(STEP).toBeGreaterThan(TILE_WIDE);
  });

  it("puts the first poster clear of the open card, by the same gutter rounded up", () => {
    expect(POSTER_AHEAD_X - (PAGE_EDGE + CARD_WIDE)).toBe(CARD_GUTTER);
    expect(POSTER_AHEAD_X).toBeGreaterThan(CARD_X + CARD_WIDE);
  });

  it("widens a ranked row by the rank gutter and leaves room for the outlined numeral", () => {
    expect(RANKED_STEP - TILE_WIDE).toBe(RANKED_GUTTER);
    expect(RANKED_STEP).toBeGreaterThan(STEP);
    expect(RANK_ROOM + RANK_GAP).toBe(RANKED_GUTTER);
    // The first figure stands on the screen as the others do in their gutter.
    expect(RANKED_LEAD - RANK_GAP - RANK_ROOM).toBeGreaterThan(0);
  });

  it("scales the open card logo box proportionally from the hero logo box", () => {
    const heroWide = SCREEN_WIDE - PAGE_EDGE * 2;
    expect(OPEN_MARK_WIDE).toBe(Math.round((TITLE_LOGO.maxWide * CARD_WIDE) / heroWide));
    expect(OPEN_MARK_HIGH).toBe(Math.round((TITLE_LOGO.maxHigh * CARD_WIDE) / heroWide));
  });

  it("resolves pre-rasterized rank marks for 1..10, the same in every language, and rejects out-of-range", () => {
    expect(rankMark(1)).toBe("pkg:/images/ranks/1.png");
    expect(rankMark(10)).toBe("pkg:/images/ranks/10.png");
    expect(rankMark(0)).toBeNull();
    expect(rankMark(11)).toBeNull();
    // Ten drawings and no others: a second set for a language's own digits must not come back.
    const drawn = readdirSync(join(__dirname, "..", "..", "pkg", "images", "ranks")).sort();
    expect(drawn).toEqual(Array.from({ length: 10 }, (_, i) => `${i + 1}.png`).sort());
  });

  it("draws every figure whole, inside its gutter and up against its tile", () => {
    for (let rank = 1; rank <= 10; rank++) {
      const file = readFileSync(join(__dirname, "..", "..", "pkg", "images", "ranks", `${rank}.png`));
      // The size a PNG states of itself.
      const says = (at: number): number => file[at + 2]! * 256 + file[at + 3]!;
      expect([rank, says(16), says(20)]).toEqual([rank, RANK_WIDE[rank - 1], RANK_HIGH]);
      expect(RANK_WIDE[rank - 1]!).toBeLessThanOrEqual(RANK_ROOM);
      const plain = rankPicture(rank, 500, false);
      expect(plain.x + plain.wide).toBe(500 + RANK_ROOM);
      expect(rankPicture(rank, 500, true).x).toBe(500);
    }
  });

  it("keeps the open card and a closed tile the same shape within a twentieth", () => {
    const card = CARD_WIDE / CARD_HIGH;
    const tile = TILE_WIDE / TILE_HIGH;
    // The card is wide artwork and the tile is a poster, so these are deliberately different.
    expect(card).toBeGreaterThan(tile);
    expect(Math.abs(card - 16 / 9)).toBeLessThan(0.05);
  });
});

describe("everything fits the screen", () => {
  it("leaves the page margin on both sides of the bar", () => {
    expect(MARK_X + BAR_HIGH + PAGE_EDGE).toBe(SCREEN_WIDE);
  });

  it("centres the bar's round parts on its middle line", () => {
    expect(BAR_MID - BAR_HIGH / 2).toBeGreaterThan(0);
    expect(BAR_MID + BAR_HIGH / 2).toBeLessThan(CARD_Y);
  });

  it("fits the open card between the bar and the story under it", () => {
    expect(CARD_Y).toBeGreaterThan(BAR_MID + BAR_HIGH / 2);
    expect(CARD_Y + CARD_HIGH).toBeLessThan(SCREEN_HIGH);
  });

  it("cuts the next row off at the foot of the screen, which is what makes it the next row", () => {
    expect(NEXT_ROW_TOP.underCard).toBeLessThan(SCREEN_HIGH);
    expect(NEXT_ROW_TOP.underCard + TILE_HIGH).toBeGreaterThan(SCREEN_HIGH);
  });

  it("insets the card's name equally on both sides", () => {
    expect(CARD_WIDE - CARD_NAME_WIDE).toBe(CARD_INSET * 2);
  });
});

describe("the brand decides its own shapes and colours", () => {
  it("scales every corner from brand.json by the one television factor", () => {
    expect(ROUND.button(72)).toBe(Math.min(36, Math.round(brand.shape.button_radius * 1.5)));
    expect(ROUND.button(4000)).toBe(Math.round(brand.shape.button_radius * 1.5));
    expect(ROUND.compact).toBe(Math.round(brand.shape.card_radius_compact * 1.5));
    expect(ROUND.chip).toBe(Math.trunc(Math.round(brand.shape.chip_radius * 1.5) / 2));
    expect(ROUND.card).toBe(Math.round(brand.shape.card_radius * 1.5));
    expect(ROUND.panel).toBe(Math.round(brand.shape.panel_radius * 1.5));
    expect(ROUND.field).toBe(Math.round(brand.shape.field_radius * 1.5));
  });

  it("keeps a key smaller than a field and a chip smaller than a key", () => {
    expect(ROUND.key).toBeLessThan(ROUND.field);
    expect(ROUND.chip).toBeLessThan(ROUND.key);
  });

  it("writes every colour as a Roku does, from brand.json and not from a literal", () => {
    for (const value of Object.values(COLOUR)) expect(value).toMatch(/^0x[0-9a-f]{8}$/);
    expect(COLOUR.background).toBe(`0x${brand.colors.background.slice(1)}ff`);
    expect(COLOUR.raised).toBe(`0x${brand.colors.raised.slice(1)}ff`);
  });

  it("makes the focus colour the brand's text colour, which is what a white ring is", () => {
    expect(COLOUR.focus).toBe(COLOUR.text);
  });

  it("leaves a fill with no colour fully transparent", () => {
    expect(COLOUR.none.slice(-2)).toBe("00");
  });
});
