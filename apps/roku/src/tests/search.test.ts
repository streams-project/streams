// TV Search keyboard, Hangul/Kana composition, recommendations, and zone transitions.

import { readFileSync } from "node:fs";
import { join } from "node:path";

import type { NavItem, Screen, Tile } from "../contract";
import {
  BELL_TAB,
  DIGIT_KEYS,
  ENGLISH_LETTERS,
  SEARCH_ACROSS,
  SEARCH_TAB,
  SearchState,
  WHO_TAB,
  appendLetter,
  deleteLetter,
  gridMove,
  makeLetterKeys,
  moveLetterPlace,
  ownLettersOf,
  pressLetterPlace,
  recommendedFromScreen,
  tilesFromSearchScreen,
  topKeyAt,
} from "../focus";

const ROOT = join(__dirname, "..", "..", "..", "..");
const EN = JSON.parse(readFileSync(join(ROOT, "strings/en.json"), "utf8")) as Record<string, string>;
const AR = JSON.parse(readFileSync(join(ROOT, "strings/ar.json"), "utf8")) as Record<string, string>;
const KO = JSON.parse(readFileSync(join(ROOT, "strings/ko.json"), "utf8")) as Record<string, string>;

const TABS: NavItem[] = [
  { id: "home", label: "Home", screen: "home" },
  { id: "series", label: "Series", screen: "series" },
];
const GENRES: NavItem[] = [
  { id: "g1", label: "Drama", screen: "genre", genre: "drama" },
  { id: "g2", label: "Comedy", screen: "genre", genre: "comedy" },
];

function tile(n: number): Tile {
  return { title: `movie:${n}` as const, name: `Sample ${n}` };
}

describe("LetterKeys and LetterPlace", () => {
  it("lays out English letters in 4 full lines of 7 plus the top control row", () => {
    const keys = makeLetterKeys({ letters: ENGLISH_LETTERS, globe: false });
    expect(keys.lines).toBe(5);
    expect(keys.tops).toEqual(["space", "digits", "delete"]);
    expect(keys.at(1, 0)).toBe("a");
    expect(keys.at(1, 6)).toBe("g");
    expect(keys.at(4, 5)).toBe("'");
    expect(keys.at(4, 6)).toBe("-");
    expect(keys.at(0, 0)).toBeNull();
  });

  it("includes the Globe toggle for non-Latin scripts and mirrors LTR sets in RTL mode", () => {
    const arOwn = ownLettersOf(AR);
    expect(arOwn.length).toBeGreaterThan(20);
    const arKeys = makeLetterKeys({ letters: arOwn, globe: true, mirrored: false });
    expect(arKeys.tops).toEqual(["space", "digits", "globe", "delete"]);
    expect(topKeyAt({ line: 0, column: 4 }, arKeys)).toBe("globe");

    const enInRtl = makeLetterKeys({ letters: ENGLISH_LETTERS, globe: true, mirrored: true });
    expect(enInRtl.at(1, SEARCH_ACROSS - 1)).toBe("a");
    expect(enInRtl.at(1, 0)).toBe("g");
  });

  it("snaps Down onto the nearest letter on a short bottom line", () => {
    const keys = makeLetterKeys({ letters: "abcdefgh", globe: false });
    expect(keys.lines).toBe(3); // line 0 controls, line 1 a..g, line 2 h at col 0
    const next = moveLetterPlace({ line: 1, column: 5 }, "down", keys);
    expect(next).toEqual({ line: 2, column: 0 });
  });

  it("walks the top row spans with Left and Right", () => {
    const keys = makeLetterKeys({ letters: DIGIT_KEYS, globe: true });
    const right1 = moveLetterPlace({ line: 0, column: 0 }, "right", keys);
    expect(right1).toEqual({ line: 0, column: 2 });
    const right2 = moveLetterPlace(right1!, "right", keys);
    expect(right2).toEqual({ line: 0, column: 4 });
    const right3 = moveLetterPlace(right2!, "right", keys);
    expect(right3).toEqual({ line: 0, column: 5 });
    expect(moveLetterPlace(right3!, "right", keys)).toBeNull();
  });
});

describe("Hangul Jamo and Kana voicing composition", () => {
  it("composes Hangul syllables and deletes Jamo by Jamo", () => {
    expect(ownLettersOf(KO).length).toBeGreaterThan(20);
    let text = "";
    for (const ch of ["ㅎ", "ㅏ", "ㄴ", "ㄱ", "ㅡ", "ㄹ"]) {
      text = appendLetter(text, ch);
    }
    expect(text).toBe("한글");
    text = deleteLetter(text);
    expect(text).toBe("한그");
    text = deleteLetter(text);
    expect(text).toBe("한ㄱ");
    text = deleteLetter(text);
    expect(text).toBe("한");
  });

  it("detaches jongseong when a vowel follows a closed Hangul syllable", () => {
    let text = "";
    for (const ch of ["ㄱ", "ㅏ", "ㄴ", "ㅏ"]) text = appendLetter(text, ch);
    expect(text).toBe("가나");
  });

  it("applies Kana dakuten and handakuten voicing marks", () => {
    expect(appendLetter("か", "゛")).toBe("が");
    expect(appendLetter("は", "゜")).toBe("ぱ");
    expect(appendLetter("カ", "゛")).toBe("ガ");
    expect(appendLetter("ハ", "゜")).toBe("パ");
  });

  it("formats digits according to language.digits when pressing numeric keys", () => {
    const keys = makeLetterKeys({ letters: DIGIT_KEYS, globe: true });
    expect(pressLetterPlace({ line: 1, column: 0 }, "", keys, "arab")).toBe("١");
  });
});

describe("server recommendations and SearchState zones", () => {
  it("keeps the server's recommended title and tile order from /v1/screens/search", () => {
    const screen: Screen = {
      name: "search",
      ttl_s: 300,
      sections: [
        {
          id: "recommended",
          kind: "grid",
          title: "Your Search Recommendations",
          tiles: [tile(7), tile(2), tile(9)],
        },
      ],
    };
    const rec = recommendedFromScreen(screen);
    expect(rec.title).toBe("Your Search Recommendations");
    expect(rec.tiles.map((t) => t.title)).toEqual(["movie:7", "movie:2", "movie:9"]);

    const dedup = tilesFromSearchScreen({
      name: "search",
      ttl_s: 60,
      sections: [
        { id: "s1", kind: "grid", tiles: [tile(1), tile(2)] },
        { id: "s2", kind: "grid", tiles: [tile(2), tile(3)] },
      ],
    });
    expect(dedup.map((t) => t.title)).toEqual(["movie:1", "movie:2", "movie:3"]);
  });

  it("reaches both WHO_TAB and BELL_TAB from TopBar when signed in", () => {
    const s = new SearchState();
    const ctx = {
      tabs: TABS,
      genres: GENRES,
      words: EN,
      rtl: false,
      hasWho: true,
      hasBell: true,
      personName: "Nadia",
    };
    // Move up from line 1 -> line 0 -> TopBar (starts at SEARCH_TAB)
    s.press("up", ctx);
    s.press("up", ctx);
    expect(s.zone).toBe("top");
    expect(s.tab).toBe(SEARCH_TAB);

    s.press("left", ctx);
    expect(s.tab).toBe(WHO_TAB);
    expect(s.press("ok", ctx)).toEqual({ kind: "open_who" });

    s.press("right", ctx); // SEARCH_TAB
    s.press("right", ctx); // Home (0)
    s.press("right", ctx); // Series (1)
    s.press("right", ctx); // BELL_TAB
    expect(s.tab).toBe(BELL_TAB);
    expect(s.press("ok", ctx)).toEqual({ kind: "open_notifications" });
  });

  it("enforces generation guards on suggestions and search results and tracks empty state", () => {
    const s = new SearchState();
    const ctx = { tabs: TABS, genres: GENRES, words: EN, rtl: false, hasWho: true, hasBell: true };
    const g1 = s.nextSuggestGeneration();
    const g2 = s.nextSuggestGeneration();
    s.landSuggestions(g1, ["Stale"]);
    expect(s.suggestions).toEqual([]);
    s.landSuggestions(g2, ["Northern Harbor", "North Star"]);
    expect(s.showSuggestions()).toBe(true);

    // Press OK on 'a' -> enters loading state
    const did = s.press("ok", ctx);
    expect(did).toEqual({ kind: "text", query: "a" });
    expect(s.loadState).toBe("loading");

    // Stale search result dropped; current empty result enters "empty" state
    const sg1 = s.nextSearchGeneration();
    const sg2 = s.nextSearchGeneration();
    s.landResults(sg1, [tile(1)]);
    expect(s.loadState).toBe("loading");
    s.landResults(sg2, []);
    expect(s.loadState).toBe("empty");
    expect(s.results).toEqual([]);

    // Activating a suggestion sets query and dismisses strip
    s.zone = "suggestions";
    const act = s.press("ok", ctx);
    expect(act).toEqual({ kind: "activate_suggestion", query: "Northern Harbor" });
    expect(s.showSuggestions()).toBe(false);
    expect(s.text).toBe("Northern Harbor");
  });

  it("moves across a 4-column poster grid and leaves left edge back to letters", () => {
    expect(gridMove(0, "right", 5)).toBe(1);
    expect(gridMove(1, "down", 5)).toBe(5);
    expect(gridMove(5, "down", 5)).toBe(5);
    expect(gridMove(4, "left", 5)).toBe(4);
  });
});
