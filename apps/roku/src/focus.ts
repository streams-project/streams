// Where the viewer is on a page of rows, and what each key does there. It knows nothing about
// drawing.
//
// A port of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/browse/Browse.kt:55-152` and the
// `press` and `choose` of `Browse.kt:218-253`. The television surface keeps this apart from the
// drawing so a key map can be checked without a screen; `src/tests/focus.test.ts` is that check,
// and it needs no Roku.
//
// The rules it carries are note 187's: Back walks out the way the viewer came in, one level at a
// time, and only a root page leaves the app
// (`notes/187-tv-navigation-per-page-2026-11-08.md:16-19`, and its row "Browse" at line 44).

import type { GateLine, NavItem, Profile, Screen, Section, Tile, TitleKey } from "./contract";
import { KEY, comingDayWords, fill, number as formatNumber, say, type CalendarParts } from "./words";
import type { Word } from "./keys";
import { REACH, SCREEN_HIGH } from "./numbers";

/** The place of the search button, to the left of the first tab. (`TopBar.kt:31`) */
export const SEARCH_TAB = -2;

/** The place of the profile, to the left of search. (`TopBar.kt:34`) */
export const WHO_TAB = -3;

/** The place of the notifications bell, to the right of the last tab when signed in (`Feed.java:47`). */
export const BELL_TAB = -4;

/** The three places the remote can be on a page of rows. (`Browse.kt:55`) */
export type Where = "top" | "hero" | "row";

/** What pressing OK on a page of rows means. The caller turns it into an address. */
export type Choice =
  | { kind: "who" }
  | { kind: "search" }
  | { kind: "notifications" }
  | { kind: "tab"; at: number }
  | { kind: "title"; title: TitleKey }
  | { kind: "watch"; title: TitleKey }
  | { kind: "nothing" };

/** A series, by its key. `movie:` and `tv:` are the only two kinds. (`TitlePage.kt:56`) */
function isSeries(title: TitleKey): boolean {
  return title.startsWith("tv:");
}

export class PageFocus {
  rows: Section[];
  tabs: number;
  hero: boolean;
  bell: boolean;
  where: Where;
  row = 0;
  tab: number;
  button = 0;

  /** The tab this page is: Back brings a wandering focus home to it before leaving. (`Browse.kt:76`) */
  private readonly active: number;

  /**
   * Where each row was left, by the row's id: the place and the title on it. A row the viewer comes
   * back to, or sees below, opens there; a fresh answer that moved the title keeps the title.
   * (`Browse.kt:82-86`, and note 187's "Rows keep their place" at lines 74-84)
   */
  private readonly columns = new Map<string, { at: number; title: TitleKey | null }>();

  constructor(rows: Section[], tabs: number, active: number, hero: boolean, bell = false) {
    this.rows = rows;
    this.tabs = tabs;
    this.hero = hero;
    this.bell = bell;
    this.active = active;
    this.tab = active;
    this.where = hero || rows.length === 0 ? this.above() : "row";
  }

  /** The place above the rows: the hero when the page has one, the bar when it has not. (`Browse.kt:77`) */
  private above(): Where {
    return this.hero ? "hero" : "top";
  }

  /** The tile a row was left on, or its first. (`Browse.kt:88-96`) */
  columnOf(index: number): number {
    const section = this.rows[index];
    if (section === undefined) return 0;
    const tiles = section.tiles ?? [];
    const kept = this.columns.get(section.id);
    if (kept === undefined) return 0;
    if (tiles[kept.at]?.title === kept.title) return kept.at;
    const moved = tiles.findIndex((tile: Tile) => tile.title === kept.title);
    if (moved >= 0) return moved;
    return Math.min(Math.max(kept.at, 0), Math.max(tiles.length - 1, 0));
  }

  get column(): number {
    return this.columnOf(this.row);
  }

  private keep(at: number): void {
    const section = this.rows[this.row];
    if (section === undefined) return;
    this.columns.set(section.id, { at, title: (section.tiles ?? [])[at]?.title ?? null });
  }

  private lastColumn(): number {
    return (this.rows[this.row]?.tiles ?? []).length - 1;
  }

  /** The last row that exists, or -1 when the page has none. */
  private lastRow(): number {
    return this.rows.length - 1;
  }

  /**
   * Whether the page should read its next rows now: the focus is within `REACH` of the last row
   * the page holds, or the page has no rows at all and can only grow by asking.
   * (`apps/android/surfaces/tv/src/main/java/streams/tv/browse/Place.java:342-357`)
   *
   * The derivation of `REACH` is in `src/numbers.ts:119-123`, where every number this surface uses
   * lives: one row below the focused one is already partly on screen, so the second row down is the
   * first the viewer cannot see at all, and holding that one as well is this surface's own prefetch
   * margin rather than anything measured off a reference.
   */
  wantsMore(): boolean {
    return this.rows.length === 0 || (this.where === "row" && this.row >= this.lastRow() - REACH);
  }

  /** True when the key moved the focus. False means the key was not used here. (`Browse.kt:107-151`) */
  press(word: Word): boolean {
    switch (word) {
      case "up":
        if (this.where === "row" && this.row > 0) this.row -= 1;
        else if (this.where === "row") this.where = this.above();
        else if (this.where === "hero") this.where = "top";
        else return false;
        return true;
      case "down":
        if (this.where === "top" && this.hero) this.where = "hero";
        else if ((this.where === "hero" || this.where === "top") && this.rows.length > 0) {
          this.where = "row";
          this.row = 0;
        } else if (this.where === "row" && this.row < this.lastRow()) this.row += 1;
        else return false;
        return true;
      case "left":
        if (this.where === "top" && this.tab === BELL_TAB) this.tab = this.tabs > 0 ? this.tabs - 1 : SEARCH_TAB;
        else if (this.where === "top" && this.tab > 0) this.tab -= 1;
        else if (this.where === "top" && this.tab === 0) this.tab = SEARCH_TAB;
        else if (this.where === "top" && this.tab === SEARCH_TAB) this.tab = WHO_TAB;
        else if (this.where === "hero") this.button = 0;
        else if (this.where === "row" && this.column > 0) this.keep(this.column - 1);
        else return false;
        return true;
      case "right":
        if (this.where === "top" && this.tab === WHO_TAB) this.tab = SEARCH_TAB;
        else if (this.where === "top" && this.tab === SEARCH_TAB) {
          if (this.tabs > 0) this.tab = 0;
          else if (this.bell) this.tab = BELL_TAB;
          else return false;
        } else if (this.where === "top" && this.tab === BELL_TAB) return false;
        else if (this.where === "top" && this.tab < this.tabs - 1) this.tab += 1;
        else if (this.where === "top" && this.tab === this.tabs - 1 && this.bell) this.tab = BELL_TAB;
        else if (this.where === "hero") this.button = 1;
        else if (this.where === "row" && this.column < this.lastColumn()) this.keep(this.column + 1);
        else return false;
        return true;
      case "back":
        if (this.where === "row") this.where = this.above();
        else if (this.where === "hero") this.where = "top";
        // Focus wandered along the bar without choosing: Back brings it home to this page's tab
        // first, and only then leaves the page. (note 187, the Browse row at line 44)
        else if (this.tab !== this.active) this.tab = this.active;
        else return false;
        return true;
      case "ok":
        return false;
      default:
        return false;
    }
  }

  /**
   * What OK means where the remote is now. The hero's first button plays a film and opens a series,
   * because a series has an episode to pick. (`Browse.kt:218-230`)
   */
  choose(lead: Tile | null): Choice {
    if (this.where === "top" && this.tab === WHO_TAB) return { kind: "who" };
    if (this.where === "top" && this.tab === SEARCH_TAB) return { kind: "search" };
    if (this.where === "top" && this.tab === BELL_TAB) return { kind: "notifications" };
    if (this.where === "top") return { kind: "tab", at: this.tab };
    if (this.where === "row") {
      const tile = (this.rows[this.row]?.tiles ?? [])[this.column];
      return tile === undefined ? { kind: "nothing" } : { kind: "title", title: tile.title };
    }
    if (lead === null) return { kind: "nothing" };
    if (this.button === 1 || isSeries(lead.title)) return { kind: "title", title: lead.title };
    return { kind: "watch", title: lead.title };
  }

  /**
   * Whether the page should read its next rows: the focus has come within `reach` of the last row
   * the page holds, or the page has no rows at all and can only grow by asking.
   * (`Browse.kt:196-204`)
   */
  withinReach(reach: number): boolean {
    if (this.rows.length === 0) return true;
    return this.where === "row" && this.row >= this.lastRow() - reach;
  }
}

// ------------------------------------------------------------------------------------ Search

/** Measured layout constants on the 1920x1080 TV grid (`LetterGrid.kt`, `Search.kt`, `PosterGrid.kt`). */
export const SEARCH_ACROSS = 7;
export const SEARCH_CELL = 62;
export const SEARCH_STEP = 66;
export const SEARCH_SETTLE_MS = 350;
export const SEARCH_GENRES_LIMIT = 6;

export const SEARCH_GRID_Y = 160;
export const SEARCH_GENRES_WIDE = 440;
export const SEARCH_RIGHT_X = 566;
export const SEARCH_RIGHT_WIDE = 1280;
export const SEARCH_HEADING_Y = 150;
export const SEARCH_SUGGEST_Y = 212;
export const SEARCH_SUGGEST_HIGH = 54;
export const SEARCH_SUGGEST_GAP = 12;
export const SEARCH_RESULTS_Y = 232;
export const SEARCH_RESULTS_WITH_SUGGEST_Y = 288;

/** Four-across portrait poster grid (`PosterGrid.kt:29-35`). */
export const POSTERS_ACROSS = 4;
export const POSTER_GRID_WIDE = 296;
export const POSTER_GRID_HIGH = 414;
export const POSTER_GRID_GAP = 10;

/** English letters (28 chars = 4 full lines of 7) and digits/marks (14 chars = 2 full lines of 7). */
export const ENGLISH_LETTERS = "abcdefghijklmnopqrstuvwxyz'-";
export const DIGIT_KEYS = "1234567890-&:.";

export type TopKey = "space" | "digits" | "globe" | "delete";

export interface ColRange {
  first: number;
  last: number;
}

export interface LetterKeys {
  readonly letters: string[];
  readonly globe: boolean;
  readonly mirrored: boolean;
  readonly switchWord: string;
  readonly lines: number;
  readonly tops: readonly TopKey[];
  readonly parts: readonly ColRange[];
  readonly high: number;
  at(line: number, column: number): string | null;
}

/** Splits a string into Unicode codepoint characters so surrogate pairs stay intact. */
function charsOf(raw: string): string[] {
  return Array.from(raw);
}

/** Builds the 7-column keyboard layout for the active alphabet/mode (`LetterGrid.kt:38-67`). */
export function makeLetterKeys(options: {
  letters: string;
  globe: boolean;
  mirrored?: boolean;
  switchWord?: string;
}): LetterKeys {
  const letters = charsOf(options.letters);
  const globe = options.globe;
  const mirrored = options.mirrored === true;
  const switchWord = options.switchWord ?? "123";
  const lines = 1 + Math.ceil(letters.length / SEARCH_ACROSS);
  const tops: TopKey[] = globe
    ? ["space", "digits", "globe", "delete"]
    : ["space", "digits", "delete"];
  const parts: ColRange[] = globe
    ? [
        { first: 0, last: 1 },
        { first: 2, last: 3 },
        { first: 4, last: 4 },
        { first: 5, last: 6 },
      ]
    : [
        { first: 0, last: 2 },
        { first: 3, last: 4 },
        { first: 5, last: 6 },
      ];
  return {
    letters,
    globe,
    mirrored,
    switchWord,
    lines,
    tops,
    parts,
    high: lines * SEARCH_STEP,
    at(line: number, column: number): string | null {
      if (line < 1 || column < 0 || column >= SEARCH_ACROSS) return null;
      const index = (line - 1) * SEARCH_ACROSS + (mirrored ? SEARCH_ACROSS - 1 - column : column);
      return letters[index] ?? null;
    },
  };
}

/** Extracts the profile language's own letter set from `words["search.letters"]` (`Search.kt:155`). */
export function ownLettersOf(words: Record<string, string>): string {
  const raw = say(words, KEY.searchLetters);
  return charsOf(raw)
    .filter((ch) => ch.trim() !== "" && ch !== "\u200F" && ch !== "\u200E")
    .join("");
}

/** A cursor position on `LetterGrid`. Line 0 holds Space, 123, optional Globe, and Delete. */
export interface LetterPlace {
  readonly line: number;
  readonly column: number;
}

export function topKeyAt(place: LetterPlace, keys: LetterKeys): TopKey | null {
  if (place.line !== 0) return null;
  const part = keys.parts.findIndex((range) => place.column >= range.first && place.column <= range.last);
  return keys.tops[part < 0 ? 0 : part] ?? null;
}

/** Moves the cursor within `LetterGrid`, returning null when leaving an outer edge (`LetterGrid.kt:80-104`). */
export function moveLetterPlace(
  place: LetterPlace,
  word: Word,
  keys: LetterKeys,
): LetterPlace | null {
  const fits = (next: LetterPlace): boolean => next.line === 0 || keys.at(next.line, next.column) !== null;
  const lastLine = keys.lines - 1;
  const nearest = (line: number): LetterPlace | null => {
    let best: LetterPlace | null = null;
    let bestDist = 999;
    for (let col = 0; col < SEARCH_ACROSS; col++) {
      const cand: LetterPlace = { line, column: col };
      if (!fits(cand)) continue;
      const dist = Math.abs(col - place.column);
      if (dist < bestDist) {
        bestDist = dist;
        best = cand;
      }
    }
    return best;
  };
  switch (word) {
    case "up":
      return place.line > 0 ? { line: place.line - 1, column: place.column } : null;
    case "down": {
      const below: LetterPlace = { line: place.line + 1, column: place.column };
      if (fits(below)) return below;
      if (place.line + 1 <= lastLine) return nearest(place.line + 1);
      return null;
    }
    case "left":
      if (place.line === 0) {
        const part = keys.parts.findIndex(
          (range) => place.column >= range.first && place.column <= range.last,
        );
        return part > 0 ? { line: 0, column: keys.parts[part - 1]!.first } : null;
      }
      if (place.column > 0) {
        const cand: LetterPlace = { line: place.line, column: place.column - 1 };
        return fits(cand) ? cand : null;
      }
      return null;
    case "right":
      if (place.line === 0) {
        const part = keys.parts.findIndex(
          (range) => place.column >= range.first && place.column <= range.last,
        );
        return part >= 0 && part < keys.parts.length - 1
          ? { line: 0, column: keys.parts[part + 1]!.first }
          : null;
      }
      if (place.column < SEARCH_ACROSS - 1) {
        const cand: LetterPlace = { line: place.line, column: place.column + 1 };
        return fits(cand) ? cand : null;
      }
      return null;
    default:
      return null;
  }
}

// --------------------------------------------------------------------------- Hangul + Kana helpers

const HANGUL_BASE = 0xac00;
const HANGUL_END = 0xd7a3;

const CHOSEONG = [
  "ㄱ", "ㄲ", "ㄴ", "ㄷ", "ㄸ", "ㄹ", "ㅁ", "ㅂ", "ㅃ", "ㅅ",
  "ㅆ", "ㅇ", "ㅈ", "ㅉ", "ㅊ", "ㅋ", "ㅌ", "ㅍ", "ㅎ",
];

const JUNGSEONG = [
  "ㅏ", "ㅐ", "ㅑ", "ㅒ", "ㅓ", "ㅔ", "ㅕ", "ㅖ", "ㅗ", "ㅘ",
  "ㅙ", "ㅚ", "ㅛ", "ㅜ", "ㅝ", "ㅞ", "ㅟ", "ㅠ", "ㅡ", "ㅢ", "ㅣ",
];

function hangul(cho: number, jung: number, jong = 0): string {
  return String.fromCharCode(HANGUL_BASE + (cho * 21 + jung) * 28 + jong);
}

const SINGLE_JONG: Record<string, number> = {
  "ㄱ": 1, "ㄲ": 2, "ㄴ": 4, "ㄷ": 7, "ㄹ": 8, "ㅁ": 16,
  "ㅂ": 17, "ㅅ": 19, "ㅆ": 20, "ㅇ": 21, "ㅈ": 22, "ㅊ": 23,
  "ㅋ": 24, "ㅌ": 25, "ㅍ": 26, "ㅎ": 27,
};

function combineJong(firstJong: number, c: string): number {
  if (firstJong === 1 && c === "ㅅ") return 3;
  if (firstJong === 4) {
    if (c === "ㅈ") return 5;
    if (c === "ㅎ") return 6;
  }
  if (firstJong === 8) {
    if (c === "ㄱ") return 9;
    if (c === "ㅁ") return 10;
    if (c === "ㅂ") return 11;
    if (c === "ㅅ") return 12;
    if (c === "ㅌ") return 13;
    if (c === "ㅍ") return 14;
    if (c === "ㅎ") return 15;
  }
  if (firstJong === 17 && c === "ㅅ") return 18;
  return 0;
}

const DECOMPOSE_JONG: Record<number, number> = {
  3: 1, 5: 4, 6: 4, 9: 8, 10: 8, 11: 8, 12: 8, 13: 8, 14: 8, 15: 8, 18: 17,
};

const DETACH_JONG: Record<number, [number, number]> = {
  1: [0, 0], 2: [0, 1], 3: [1, 9], 4: [0, 2], 5: [4, 12], 6: [4, 18],
  7: [0, 3], 8: [0, 5], 9: [8, 0], 10: [8, 6], 11: [8, 7], 12: [8, 9],
  13: [8, 16], 14: [8, 17], 15: [8, 18], 16: [0, 6], 17: [0, 7], 18: [17, 9],
  19: [0, 9], 20: [0, 10], 21: [0, 11], 22: [0, 12], 23: [0, 14], 24: [0, 15],
  25: [0, 16], 26: [0, 17], 27: [0, 18],
};

const DAKUTEN: Record<string, string> = {
  "か": "が", "き": "ぎ", "く": "ぐ", "け": "げ", "こ": "ご",
  "さ": "ざ", "し": "じ", "す": "ず", "せ": "ぜ", "そ": "ぞ",
  "た": "だ", "ち": "ぢ", "つ": "づ", "て": "で", "と": "ど",
  "は": "ば", "ひ": "び", "ふ": "ぶ", "へ": "べ", "ほ": "ぼ",
  "う": "ゔ",
  "カ": "ガ", "キ": "ギ", "ク": "グ", "ケ": "ゲ", "コ": "ゴ",
  "サ": "ザ", "シ": "ジ", "ス": "ズ", "セ": "ゼ", "ソ": "ゾ",
  "タ": "ダ", "チ": "ヂ", "ツ": "ヅ", "テ": "デ", "ト": "ド",
  "ハ": "バ", "ヒ": "ビ", "フ": "ブ", "ヘ": "ベ", "ホ": "ボ",
  "ウ": "ヴ",
};

const HANDAKUTEN: Record<string, string> = {
  "は": "ぱ", "ひ": "ぴ", "ふ": "ぷ", "へ": "ぺ", "ほ": "ぽ",
  "ハ": "パ", "ヒ": "ピ", "フ": "プ", "ヘ": "ペ", "ホ": "ポ",
};

function voiceKana(last: string, mark: string): string | null {
  if (mark === "゛" || mark === "\u309B") return DAKUTEN[last] ?? null;
  if (mark === "゜" || mark === "\u309C") return HANDAKUTEN[last] ?? null;
  return null;
}

/** Appends one character with Hangul Jamo and Kana voicing composition (`LetterGrid.kt:187-227`). */
export function appendLetter(text: string, c: string, digits = "latn"): string {
  const list = charsOf(text);
  const last = list.length > 0 ? list[list.length - 1]! : null;
  const prefix = list.slice(0, -1).join("");

  if (c === "゛" || c === "\u309B" || c === "゜" || c === "\u309C") {
    if (last !== null) {
      const voiced = voiceKana(last, c);
      if (voiced !== null) return prefix + voiced;
    }
    return text + c;
  }

  if (last !== null) {
    const vIdx = JUNGSEONG.indexOf(c);
    const cIdx = CHOSEONG.indexOf(c);
    const lastCho = CHOSEONG.indexOf(last);
    if (lastCho >= 0 && vIdx >= 0) {
      return prefix + hangul(lastCho, vIdx, 0);
    }
    const lastCode = last.charCodeAt(0);
    if (lastCode >= HANGUL_BASE && lastCode <= HANGUL_END) {
      const code = lastCode - HANGUL_BASE;
      const cho = Math.trunc(code / (21 * 28));
      const jung = Math.trunc((code % (21 * 28)) / 28);
      const jong = code % 28;
      if (vIdx >= 0 && jong > 0) {
        const detached = DETACH_JONG[jong];
        if (detached !== undefined) {
          return prefix + hangul(cho, jung, detached[0]) + hangul(detached[1], vIdx, 0);
        }
      } else if (cIdx >= 0) {
        if (jong === 0) {
          const j = SINGLE_JONG[c] ?? 0;
          if (j > 0) return prefix + hangul(cho, jung, j);
        } else {
          const comp = combineJong(jong, c);
          if (comp > 0) return prefix + hangul(cho, jung, comp);
        }
      }
    }
  }
  return text + formatNumber(c, digits);
}

/** Deletes one character, decomposing Hangul syllables Jamo by Jamo (`LetterGrid.kt:229-243`). */
export function deleteLetter(text: string): string {
  const list = charsOf(text);
  if (list.length === 0) return "";
  const last = list[list.length - 1]!;
  const prefix = list.slice(0, -1).join("");
  const lastCode = last.charCodeAt(0);
  if (lastCode >= HANGUL_BASE && lastCode <= HANGUL_END) {
    const code = lastCode - HANGUL_BASE;
    const cho = Math.trunc(code / (21 * 28));
    const jung = Math.trunc((code % (21 * 28)) / 28);
    const jong = code % 28;
    if (jong > 0) {
      const rem = DECOMPOSE_JONG[jong] ?? 0;
      return prefix + hangul(cho, jung, rem);
    }
    return prefix + CHOSEONG[cho]!;
  }
  return prefix;
}

/** Applies the currently focused key of `LetterGrid` to `text` (`LetterGrid.kt:107-113`). */
export function pressLetterPlace(
  place: LetterPlace,
  text: string,
  keys: LetterKeys,
  digits = "latn",
): string {
  const top = topKeyAt(place, keys);
  if (top === "space") return `${text} `;
  if (top === "delete") return deleteLetter(text);
  if (top === "globe" || top === "digits") return text;
  const letter = keys.at(place.line, place.column);
  return letter !== null ? appendLetter(text, letter, digits) : text;
}

/** Moves an index inside a 4-across poster grid, clamping at edges (`PosterGrid.kt:37-44`). */
export function gridMove(at: number, word: Word, last: number): number {
  if (last < 0) return 0;
  switch (word) {
    case "up":
      return at >= POSTERS_ACROSS ? at - POSTERS_ACROSS : at;
    case "down":
      return at + POSTERS_ACROSS <= last ? at + POSTERS_ACROSS : at;
    case "left":
      return at % POSTERS_ACROSS > 0 ? at - 1 : at;
    case "right":
      return at % POSTERS_ACROSS < POSTERS_ACROSS - 1 && at < last ? at + 1 : at;
    default:
      return at;
  }
}

/**
 * Extracts the server-built recommendations from `GET /v1/screens/search` (`ecf5dc8c`).
 * Keeps the server's exact section title and tile order.
 */
export function recommendedFromScreen(screen: Screen): { title: string | null; tiles: Tile[] } {
  const section =
    screen.sections.find((s) => s.id === "recommended") ??
    screen.sections.find((s) => (s.tiles ?? []).length > 0);
  if (section === undefined) return { title: null, tiles: [] };
  const rawTitle = section.title?.trim() ?? "";
  return {
    title: rawTitle !== "" ? rawTitle : null,
    tiles: section.tiles ?? [],
  };
}

/** Collects distinct tiles from a `/v1/search?q=` Screen response in server order. */
export function tilesFromSearchScreen(screen: Screen): Tile[] {
  const seen = new Set<string>();
  const out: Tile[] = [];
  for (const section of screen.sections) {
    for (const tile of section.tiles ?? []) {
      if (seen.has(tile.title)) continue;
      seen.add(tile.title);
      out.push(tile);
    }
  }
  return out;
}

// ------------------------------------------------------------------------------------ Search State

export type SearchZone = "top" | "letters" | "genres" | "suggestions" | "results";
export type SearchLoadState = "idle" | "loading" | "ready" | "empty";

export type SearchDid =
  | { kind: "none" }
  | { kind: "moved" }
  | { kind: "text"; query: string }
  | { kind: "activate_suggestion"; query: string }
  | { kind: "open_who" }
  | { kind: "open_notifications" }
  | { kind: "go_tab"; item: NavItem }
  | { kind: "go_genre"; genre: string }
  | { kind: "open_title"; title: string }
  | { kind: "back" };

export interface SearchContext {
  tabs: NavItem[];
  genres: NavItem[];
  words: Record<string, string>;
  rtl: boolean;
  hasWho: boolean;
  hasBell: boolean;
  personName?: string;
}

/** Full TV Search state machine (`Search.kt:60-415`) plus `WHO_TAB` & `BELL_TAB` reachability. */
export class SearchState {
  text = "";
  recommendedTitle: string | null = null;
  offered: Tile[] = [];
  results: Tile[] = [];
  loadState: SearchLoadState = "idle";
  suggestions: string[] = [];
  suggestionsOpen = false;
  suggestion = 0;
  suggestGeneration = 0;
  searchGeneration = 0;
  submittedQuery: string | null = null;
  initialSuggestStarted = false;

  zone: SearchZone = "letters";
  place: LetterPlace = { line: 1, column: 0 };
  tab: number = SEARCH_TAB;
  genre = 0;
  result = 0;
  english = false;
  digits = false;

  nextSuggestGeneration(): number {
    this.suggestGeneration += 1;
    return this.suggestGeneration;
  }

  invalidateSuggestions(): void {
    this.suggestGeneration += 1;
  }

  dismissSuggestions(): void {
    this.suggestGeneration += 1;
    this.suggestionsOpen = false;
    this.suggestion = 0;
    if (this.zone === "suggestions") this.zone = "letters";
  }

  landSuggestions(generation: number, items: string[]): void {
    if (generation !== this.suggestGeneration) return;
    const clean = items.filter((item) => item.trim() !== "");
    this.suggestions = clean;
    this.suggestionsOpen = clean.length > 0;
    this.suggestion = 0;
    if (clean.length === 0 && this.zone === "suggestions") {
      this.zone = "letters";
    }
  }

  nextSearchGeneration(): number {
    this.searchGeneration += 1;
    return this.searchGeneration;
  }

  landRecommended(title: string | null, tiles: Tile[]): void {
    this.recommendedTitle = title;
    this.offered = tiles;
    if (this.text.trim() === "" && this.result >= tiles.length) {
      this.result = Math.max(0, tiles.length - 1);
    }
  }

  landResults(generation: number, tiles: Tile[], focusIfLetters = false): void {
    if (generation !== this.searchGeneration) return;
    this.results = tiles;
    this.result = 0;
    this.loadState = tiles.length > 0 ? "ready" : "empty";
    if (tiles.length > 0 && focusIfLetters && this.zone === "letters") {
      this.zone = "results";
    }
    if (tiles.length === 0 && this.zone === "results") {
      this.zone = "letters";
    }
  }

  showSuggestions(): boolean {
    return this.suggestionsOpen && this.suggestions.length > 0;
  }

  shown(): Tile[] {
    return this.text.trim() === "" ? this.offered : this.results;
  }

  private cachedKeysSig = "";
  private cachedKeys: LetterKeys | null = null;

  keys(words: Record<string, string>, rtl: boolean): LetterKeys {
    const own = ownLettersOf(words);
    const hasOwn = own !== "" && own !== ENGLISH_LETTERS;
    const useEnglish = !hasOwn || this.english;
    const alphabet = useEnglish ? ENGLISH_LETTERS : own;
    const digitsScript = words[KEY.digits] ?? "latn";
    const sig = `${this.digits ? "1" : "0"}|${useEnglish ? "1" : "0"}|${hasOwn ? "1" : "0"}|${rtl ? "1" : "0"}|${digitsScript}|${alphabet}`;
    if (this.cachedKeys !== null && this.cachedKeysSig === sig) {
      return this.cachedKeys;
    }
    const switchWord = this.digits
      ? charsOf(alphabet).slice(0, 3).join("")
      : formatNumber("123", digitsScript);
    this.cachedKeysSig = sig;
    this.cachedKeys = makeLetterKeys({
      letters: this.digits ? DIGIT_KEYS : alphabet,
      globe: hasOwn,
      mirrored: (useEnglish || this.digits) && rtl,
      switchWord,
    });
    return this.cachedKeys;
  }

  heading(words: Record<string, string>): string {
    if (this.text.trim() !== "") return this.text;
    return this.recommendedTitle ?? say(words, KEY.searchRecommended);
  }

  press(word: Word, ctx: SearchContext): SearchDid {
    const keys = this.keys(ctx.words, ctx.rtl);
    const digitsScript = ctx.words[KEY.digits] ?? "latn";
    const shown = this.shown();
    const showSug = this.showSuggestions();

    switch (this.zone) {
      case "top": {
        if (word === "left") {
          if (this.tab === BELL_TAB) {
            this.tab = ctx.tabs.length > 0 ? ctx.tabs.length - 1 : SEARCH_TAB;
          } else if (this.tab === 0) {
            this.tab = SEARCH_TAB;
          } else if (this.tab === SEARCH_TAB) {
            if (ctx.hasWho) this.tab = WHO_TAB;
          } else if (this.tab > 0) {
            this.tab -= 1;
          }
          return { kind: "moved" };
        }
        if (word === "right") {
          if (this.tab === WHO_TAB) {
            this.tab = SEARCH_TAB;
          } else if (this.tab === SEARCH_TAB) {
            if (ctx.tabs.length > 0) this.tab = 0;
            else if (ctx.hasBell) this.tab = BELL_TAB;
          } else if (this.tab >= 0 && this.tab < ctx.tabs.length - 1) {
            this.tab += 1;
          } else if (this.tab === ctx.tabs.length - 1 && ctx.hasBell) {
            this.tab = BELL_TAB;
          }
          return { kind: "moved" };
        }
        if (word === "down") {
          this.zone = "letters";
          return { kind: "moved" };
        }
        if (word === "back") {
          this.tab = SEARCH_TAB;
          this.zone = "letters";
          return { kind: "moved" };
        }
        if (word === "ok") {
          if (this.tab === WHO_TAB) return { kind: "open_who" };
          if (this.tab === BELL_TAB) return { kind: "open_notifications" };
          if (this.tab === SEARCH_TAB) {
            this.zone = "letters";
            return { kind: "moved" };
          }
          const item = ctx.tabs[this.tab];
          if (item !== undefined) return { kind: "go_tab", item };
        }
        return { kind: "none" };
      }

      case "letters": {
        if (word === "ok") {
          const top = topKeyAt(this.place, keys);
          if (top === "globe") {
            this.english = !this.english;
            this.digits = false;
            return { kind: "moved" };
          }
          if (top === "digits") {
            this.digits = !this.digits;
            const nextKeys = this.keys(ctx.words, ctx.rtl);
            if (this.place.line >= nextKeys.lines) {
              this.place = { line: nextKeys.lines - 1, column: 0 };
            }
            return { kind: "moved" };
          }
          const nextText = pressLetterPlace(this.place, this.text, keys, digitsScript);
          if (nextText !== this.text) {
            this.submittedQuery = null;
            this.text = nextText;
            if (nextText.trim() === "") {
              this.results = [];
              this.result = 0;
              this.loadState = "idle";
            } else {
              this.loadState = "loading";
            }
            return { kind: "text", query: nextText };
          }
          return { kind: "none" };
        }
        if (word === "back") return { kind: "back" };
        const next = moveLetterPlace(this.place, word, keys);
        if (next !== null) {
          this.place = next;
          return { kind: "moved" };
        }
        if (word === "up") {
          this.zone = "top";
          return { kind: "moved" };
        }
        if (word === "down" && ctx.genres.length > 0) {
          this.genre = Math.min(this.genre, ctx.genres.length - 1);
          this.zone = "genres";
          return { kind: "moved" };
        }
        if (word === "right") {
          if (showSug && (this.place.line <= 1 || shown.length === 0)) {
            this.suggestion = Math.max(0, Math.min(this.suggestion, this.suggestions.length - 1));
            this.zone = "suggestions";
            return { kind: "moved" };
          }
          if (shown.length > 0) {
            this.result = Math.max(0, Math.min(this.result, shown.length - 1));
            this.zone = "results";
            return { kind: "moved" };
          }
          if (showSug) {
            this.suggestion = Math.max(0, Math.min(this.suggestion, this.suggestions.length - 1));
            this.zone = "suggestions";
            return { kind: "moved" };
          }
        }
        return { kind: "none" };
      }

      case "genres": {
        if (word === "up") {
          if (this.genre > 0) this.genre -= 1;
          else this.zone = "letters";
          return { kind: "moved" };
        }
        if (word === "down") {
          if (this.genre < ctx.genres.length - 1) this.genre += 1;
          return { kind: "moved" };
        }
        if (word === "right") {
          if (shown.length > 0) {
            this.result = Math.max(0, Math.min(this.result, shown.length - 1));
            this.zone = "results";
            return { kind: "moved" };
          }
          if (showSug) {
            this.suggestion = Math.max(0, Math.min(this.suggestion, this.suggestions.length - 1));
            this.zone = "suggestions";
            return { kind: "moved" };
          }
          return { kind: "none" };
        }
        if (word === "ok") {
          const g = ctx.genres[this.genre]?.genre;
          if (g !== undefined) return { kind: "go_genre", genre: g };
          return { kind: "none" };
        }
        if (word === "back") return { kind: "back" };
        return { kind: "none" };
      }

      case "suggestions": {
        if (word === "left") {
          if (this.suggestion > 0) this.suggestion -= 1;
          else this.zone = "letters";
          return { kind: "moved" };
        }
        if (word === "right") {
          if (this.suggestion < this.suggestions.length - 1) this.suggestion += 1;
          return { kind: "moved" };
        }
        if (word === "up") {
          this.zone = "top";
          return { kind: "moved" };
        }
        if (word === "down") {
          if (shown.length > 0) {
            this.result = Math.max(0, Math.min(this.result, shown.length - 1));
            this.zone = "results";
            return { kind: "moved" };
          }
          return { kind: "none" };
        }
        if (word === "ok") {
          const chosen = this.suggestions[this.suggestion];
          if (chosen !== undefined) {
            this.dismissSuggestions();
            this.submittedQuery = chosen;
            this.text = chosen;
            this.loadState = chosen.trim() === "" ? "idle" : "loading";
            return { kind: "activate_suggestion", query: chosen };
          }
          return { kind: "none" };
        }
        if (word === "back") {
          this.dismissSuggestions();
          return { kind: "moved" };
        }
        return { kind: "none" };
      }

      case "results": {
        if (word === "ok") {
          const chosen = shown[this.result];
          if (chosen !== undefined) return { kind: "open_title", title: chosen.title };
          return { kind: "none" };
        }
        if (word === "back") {
          this.zone = "letters";
          return { kind: "moved" };
        }
        if (word === "left" && this.result % POSTERS_ACROSS === 0) {
          this.zone = "letters";
          return { kind: "moved" };
        }
        if (word === "up" && this.result < POSTERS_ACROSS) {
          if (showSug) {
            this.suggestion = Math.max(0, Math.min(this.suggestion, this.suggestions.length - 1));
            this.zone = "suggestions";
          } else {
            this.zone = "top";
          }
          return { kind: "moved" };
        }
        const next = gridMove(this.result, word, shown.length - 1);
        if (next !== this.result) {
          this.result = next;
          return { kind: "moved" };
        }
        return { kind: "none" };
      }
    }
  }

  saying(ctx: SearchContext): string {
    const keys = this.keys(ctx.words, ctx.rtl);
    const digitsScript = ctx.words[KEY.digits] ?? "latn";
    switch (this.zone) {
      case "top":
        if (this.tab === WHO_TAB) return ctx.personName ?? "";
        if (this.tab === SEARCH_TAB) return say(ctx.words, KEY.navSearch);
        if (this.tab === BELL_TAB) return say(ctx.words, KEY.notificationsTitle);
        return ctx.tabs[this.tab]?.label ?? "";
      case "letters": {
        const top = topKeyAt(this.place, keys);
        if (top === "space") return say(ctx.words, KEY.saySpace);
        if (top === "delete") return say(ctx.words, KEY.sayDelete);
        if (top === "globe") return say(ctx.words, KEY.sayLetters);
        if (top === "digits") return keys.switchWord;
        const letter = keys.at(this.place.line, this.place.column);
        return letter !== null ? formatNumber(letter, digitsScript) : "";
      }
      case "genres":
        return ctx.genres[this.genre]?.label ?? "";
      case "suggestions":
        return this.suggestions[this.suggestion] ?? "";
      case "results":
        return this.shown()[this.result]?.name ?? "";
    }
  }
}

// ----------------------------------------------------------------------- Profile Gate & Menu

/** Measured 1920x1080 Profile Gate layout (`side-profiles.jpg`, `Profiles.kt`, `ProfileRow.kt`, `android-tv.md`). */
export const GATE_LAYOUT = {
  markX: 190,
  markY: 44,
  markSize: 68,
  headWide: 260,
  columnY: 168,
  rowGap: 26,
  faceLarge: 194,
  faceSmall: 130,
  faceLargeX: 193,
  faceSmallX: 225,
  nameX: 420,
  nameY: 72,
  pencil: 56,
  pencilX: 111,
  pencilY: 67,
  backdropX: 480,
} as const;

/** Measured 1920x1080 Profile Menu card layout anchored over the top-bar avatar (`ProfileMenu.kt`). */
export const PROFILE_MENU_LAYOUT = {
  inset: 12,
  linePad: 16,
  lineHigh: 84,
  face: 60,
  wide: 470,
  x: 38,
  y: 14,
} as const;

/** Formats a server `GateLine` into localized text without raw placeholders or raw dates. */
export function gateLineText(
  line: GateLine | undefined,
  titleKey: string,
  words: Record<string, string>,
  language = "en",
  today?: CalendarParts,
): string {
  if (line === undefined) return "";
  const digits = words[KEY.digits] ?? "latn";
  switch (line.kind) {
    case "ranked":
      return line.rank !== undefined
        ? fill(
            say(words, titleKey.startsWith("tv:") ? KEY.gateRankedSeries : KEY.gateRankedFilms),
            "rank",
            formatNumber(line.rank, digits),
          )
        : "";
    case "coming": {
      const formatted = comingDayWords(line.date, language, digits, today);
      if (formatted === "") return "";
      const pattern = say(words, KEY.gateComing);
      return pattern === "" ? "" : fill(pattern, "date", formatted);
    }
    case "seasons_coming": {
      const pattern = say(words, KEY.gateSeasonsComing);
      if (pattern === "") return "";
      if (!pattern.includes("{date}")) return pattern;
      const formatted = comingDayWords(line.date, language, digits, today);
      return formatted === "" ? "" : fill(pattern, "date", formatted);
    }
    default:
      return "";
  }
}

export type ProfileMenuPick =
  | { kind: "switch" }
  | { kind: "other"; person: Profile }
  | { kind: "settings" }
  | { kind: "help" };

export type ProfileMenuDid =
  | { kind: "moved" }
  | { kind: "leave" }
  | { kind: "choose"; pick: ProfileMenuPick };

/** Pure state machine for the anchored Profile Menu overlay (`ProfileMenu.kt`). */
export class ProfileMenuFocus {
  at = 0;
  readonly picks: ProfileMenuPick[];

  constructor(profiles: readonly Profile[], current: Profile | null) {
    const others = profiles.filter((p) => p.id !== current?.id);
    const showSettings = profiles.length > 0 && current?.kids !== true;
    const picks: ProfileMenuPick[] = [{ kind: "switch" }];
    for (const person of others) picks.push({ kind: "other", person });
    if (showSettings) picks.push({ kind: "settings" });
    picks.push({ kind: "help" });
    this.picks = picks;
  }

  get current(): ProfileMenuPick {
    return this.picks[Math.max(0, Math.min(this.at, this.picks.length - 1))]!;
  }

  press(word: Word): ProfileMenuDid {
    switch (word) {
      case "up":
        if (this.at > 0) this.at -= 1;
        return { kind: "moved" };
      case "down":
        if (this.at < this.picks.length - 1) this.at += 1;
        return { kind: "moved" };
      case "ok":
        return { kind: "choose", pick: this.current };
      case "left":
      case "back":
        return { kind: "leave" };
      default:
        return { kind: "moved" };
    }
  }
}

export type GateDid =
  | { kind: "none" }
  | { kind: "moved" }
  | { kind: "enter"; person: Profile }
  | { kind: "pin"; person: Profile; edit: boolean }
  | { kind: "edit"; person: Profile }
  | { kind: "add" }
  | { kind: "back" };

/** The column of profiles, with the pencil beside the one in focus and Add Profile under the last. (`Profiles.kt`) */
export class GateFocus {
  at = 0;
  /** The remote is on the pencil, to the left of the face. */
  pencil = false;

  /** Keep the remote on a row that is still there when the list has changed. */
  hold(count: number, canAdd: boolean): void {
    this.at = Math.max(0, Math.min(this.at, canAdd ? count : count - 1));
  }

  press(word: Word, profiles: readonly Profile[], canBack: boolean, canAdd = false): GateDid {
    const last = canAdd ? profiles.length : profiles.length - 1;
    const person = profiles[this.at];
    switch (word) {
      case "up":
        if (this.at <= 0) return { kind: "none" };
        this.at -= 1;
        this.pencil = false;
        return { kind: "moved" };
      case "down":
        if (this.at >= last) return { kind: "none" };
        this.at += 1;
        this.pencil = false;
        return { kind: "moved" };
      case "left":
        if (person === undefined) return { kind: "none" };
        this.pencil = true;
        return { kind: "moved" };
      case "right":
        this.pencil = false;
        return { kind: "moved" };
      case "ok":
        if (person === undefined) return canAdd && this.at === profiles.length ? { kind: "add" } : { kind: "none" };
        if (person.has_pin) return { kind: "pin", person, edit: this.pencil };
        return this.pencil ? { kind: "edit", person } : { kind: "enter", person };
      case "back":
        return canBack ? { kind: "back" } : { kind: "none" };
    }
  }
}

/** One row of the column: a profile, or Add Profile when `index` is past the last of them. */
export interface GateRow {
  index: number;
  y: number;
  focused: boolean;
}

/** Where the rows stand. The fourth and every later one scrolls the column by a row. (`Profiles.kt`) */
export function gateColumn(count: number, at: number): GateRow[] {
  const from = Math.max(0, at - 3);
  const out: GateRow[] = [];
  let y: number = GATE_LAYOUT.columnY;
  for (let index = from; index < count && y < SCREEN_HIGH; index++) {
    const focused = index === at;
    out.push({ index, y, focused });
    y += (focused ? GATE_LAYOUT.faceLarge : GATE_LAYOUT.faceSmall) + GATE_LAYOUT.rowGap;
  }
  return out;
}

/** How many digits a PIN has until the server says. */
export const PIN_DIGITS = 4;

/** A row of digits turned with Up and Down. (`PinPanel.kt`, `LockSteps.kt`) */
export class PinFocus {
  readonly digits: number[];
  at = 0;

  constructor(count: number = PIN_DIGITS) {
    this.digits = Array.from({ length: Math.max(1, count) }, () => 0);
  }

  get pin(): string {
    return this.digits.join("");
  }

  /** `turned` is a digit changed. `edge` is Left with nothing further left. */
  press(word: Word): "moved" | "turned" | "edge" | "done" | "leave" {
    switch (word) {
      case "left":
        if (this.at === 0) return "edge";
        this.at -= 1;
        return "moved";
      case "right":
        if (this.at < this.digits.length - 1) this.at += 1;
        return "moved";
      case "up":
      case "down":
        this.digits[this.at] = ((this.digits[this.at] ?? 0) + (word === "up" ? 1 : 9)) % 10;
        return "turned";
      case "ok":
        return "done";
      case "back":
        return "leave";
    }
  }
}

// ----------------------------------------------------------------------- the letter keyboard

/** What a key does. A letter key carries its text. (`Keyboard.kt`) */
export type CapPress =
  | { kind: "letter"; text: string }
  | { kind: "shift" | "marks" | "accents" | "space" | "erase" | "cancel" | "done" };

export interface Cap {
  press: CapPress;
  column: number;
  span: number;
  /** What is written on it, when that is not an icon or a word of the interface. */
  mark?: string;
}

const KEY_PAGES = {
  letters: ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm'"],
  marks: ["1234567890", "!@#$%^&*()", '_=+[]{};:"', ",.?/\\|~"],
  accents: ["àáâäãåæçèé", "êëìíîïñòóô", "õöøùúûüýßÿ", "œšžćčđğ"],
} as const;
const KEY_COLUMNS = 10;

function capLine(letters: string, from: number, upper: boolean): Cap[] {
  return Array.from(letters).map((letter, index) => {
    const text = upper ? letter.toUpperCase() : letter;
    return { press: { kind: "letter", text }, column: from + index, span: 1, mark: text };
  });
}

/** Where the viewer is on the keys, and the text so far. (`Keyboard.kt`) */
export class KeyboardFocus {
  page: keyof typeof KEY_PAGES = "letters";
  upper = false;
  row = 2;
  column = 4;

  constructor(
    public text: string = "",
    private readonly most: number = Number.MAX_SAFE_INTEGER,
  ) {}

  rows(): Cap[][] {
    const page = KEY_PAGES[this.page];
    return [
      capLine(page[0], 0, this.upper),
      capLine(page[1], 0, this.upper),
      capLine(page[2], 0, this.upper),
      [{ press: { kind: "shift" }, column: 0, span: 2 }, ...capLine(page[3], 2, this.upper)],
      [
        { press: { kind: "marks" }, column: 0, span: 2, mark: "!#$" },
        { press: { kind: "accents" }, column: 2, span: 2, mark: "àáâ" },
        { press: { kind: "space" }, column: 4, span: 3 },
        { press: { kind: "erase" }, column: 7, span: 3 },
      ],
      [
        { press: { kind: "cancel" }, column: 0, span: 5 },
        { press: { kind: "done" }, column: 5, span: 5 },
      ],
    ];
  }

  /**
   * The key under the remote. A row that stops short of the last column answers with its last key,
   * and the painter asks this same question, so the key that lights is the key that answers.
   */
  get here(): Cap {
    const row = this.rows()[this.row] ?? [];
    return (
      row.find((cap) => this.column >= cap.column && this.column < cap.column + cap.span) ??
      row[row.length - 1]!
    );
  }

  press(word: Word): "moved" | "typed" | "cancel" | "done" {
    const cap = this.here;
    switch (word) {
      case "up":
        if (this.row > 0) this.row -= 1;
        return "moved";
      case "down":
        if (this.row < 5) this.row += 1;
        return "moved";
      case "left":
        if (cap.column > 0) this.column = cap.column - 1;
        return "moved";
      case "right":
        if (cap.column + cap.span < KEY_COLUMNS) this.column = cap.column + cap.span;
        return "moved";
      case "back":
        return "cancel";
      case "ok":
        break;
    }
    const press = cap.press;
    switch (press.kind) {
      case "letter":
        this.type(press.text);
        this.upper = false;
        return "typed";
      case "space":
        this.type(" ");
        return "typed";
      case "erase":
        this.text = Array.from(this.text).slice(0, -1).join("");
        return "typed";
      case "shift":
        this.upper = !this.upper;
        return "moved";
      case "marks":
      case "accents":
        this.page = this.page === press.kind ? "letters" : press.kind;
        return "moved";
      case "cancel":
      case "done":
        return press.kind;
    }
  }

  private type(text: string): void {
    this.text = Array.from(this.text + text).slice(0, this.most).join("");
  }
}

// ----------------------------------------------------------------------- the rows of pictures

/** A themed row of pictures, each with where it sits on the server. (`PictureRows.kt`) */
export interface PictureRow {
  label: string;
  pictures: string[];
}

/** Which picture has focus. Each row remembers its own place. (`PictureRows.kt`) */
export class PictureFocus {
  row = 0;
  private readonly columns = new Map<number, number>();

  column(of: number): number {
    return this.columns.get(of) ?? 0;
  }

  press(word: Word, rows: readonly PictureRow[]): void {
    const at = this.column(this.row);
    if (word === "up" && this.row > 0) this.row -= 1;
    else if (word === "down" && this.row < rows.length - 1) this.row += 1;
    else if (word === "left" && at > 0) this.columns.set(this.row, at - 1);
    else if (word === "right" && at < (rows[this.row]?.pictures.length ?? 0) - 1) this.columns.set(this.row, at + 1);
  }

  chosen(rows: readonly PictureRow[]): string | null {
    return rows[this.row]?.pictures[this.column(this.row)] ?? null;
  }
}
