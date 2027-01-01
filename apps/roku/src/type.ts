// How wide a drawn word is, when nothing on this machine can measure one.
//
// A Roku lays a Label out itself, and the SDK publishes no way to ask how wide the result is
// before it is drawn (the Label node's field list was read on 2026-11-12,
// https://developer.roku.com/dev/docs/label, and carries `text`, `color` and `lineSpacing`; nothing
// on it answers a measurement). Every part of this surface that puts a second thing beside a word -
// the dot between two facts, the next tab along the bar - needs that answer before it can place it.
//
// So this file holds the one estimate, in one place, with what it is worth written next to it.
// `src/screens/TopBar.tsx` carried the same arithmetic privately until today; two estimates would
// have been two different wrong answers.
//
// **This is an estimate and it is named as one.** It is not a measurement and it is not in
// `src/numbers.ts`, where every number comes from a Kotlin line, from `reference/netflix-on-the-tv.md`
// or from `brand.json`. What is held against something real is in `src/tests/type.test.ts`: the
// column the bar's first tab word lands on, which the reference measured at x 642.

import { SUB_NAME } from "./numbers";

/** The four sizes of this surface, on a 1080 page. */
export const TYPE = { small: 24, medium: 30, large: 42, xlarge: 60 } as const;
export type Tier = keyof typeof TYPE;

/** How much a language's `language.text_scale` grows its words. Arabic and Persian ask for more than 1. */
export function typeFactor(scale = "1"): number {
  const n = Number(scale);
  return Number.isFinite(n) && n > 1 ? Math.min(n, 1.35) : 1;
}

/** One of those sizes, or a size a page states for itself, grown by the language. */
export function typeSize(size: Tier | number, scale = "1"): number {
  return Math.round((typeof size === "number" ? size : TYPE[size]) * typeFactor(scale));
}

/** How high the system font sets one line, as a share of its size. An assumption until a Roku measures it. */
const LINE_SHARE = 1.2;

/** What `lineSpacing` has to add for the lines of `size` to stand `line` apart, as the page is laid out for. */
export function lineGap(size: number, line: number, scale = "1"): number {
  return Math.max(0, Math.round((line - size * LINE_SHARE) * typeFactor(scale)));
}

/** The share of its type size a character takes, across a word, for the faces this surface draws. */
const PER_CHARACTER = 0.56;
/** The same for a capital of a heavy face. Over by a little, for the same reason as `textWide`. */
const PER_CAPITAL = 0.75;

/**
 * The isolation marks `fill` puts around a filled value (U+2068, U+2069). They draw nothing, so a
 * word that carries them is no wider for them, and counting them would push whatever sits beside
 * the word along by about a character each.
 * (`apps/android/surfaces/shared/src/main/kotlin/streams/shared/Theme.kt:62-67`)
 */
const INVISIBLE = /[⁦-⁩‎‏]/g;

/**
 * About how wide this word is, drawn at this type size.
 *
 * Over by a little rather than under, deliberately: every caller uses it to decide where the next
 * thing starts, and a word that is given too little room collides with what follows, while one
 * given too much leaves a gap.
 */
export function textWide(word: string, size: number): number {
  return Math.round(word.replace(INVISIBLE, "").length * size * PER_CHARACTER);
}

/**
 * Where each of these words starts, when they are drawn in a line with `gap` between them, and how
 * wide the line comes to. The first starts at nothing, so a caller adds its own corner.
 *
 * It is one function rather than arithmetic at each call site because a line of words is drawn
 * three times on this surface - the facts, the tabs, the badges - and all three have to agree about
 * what "beside" means.
 */
export function laidOut(words: string[], size: number, gap: number): { at: number[]; wide: number } {
  const at: number[] = [];
  let x = 0;
  for (const word of words) {
    at.push(x);
    x += textWide(word, size) + gap;
  }
  return { at, wide: words.length === 0 ? 0 : x - gap };
}

/** The share of its type size a character takes in wrapped body prose (lower-case proportional). */
const PROSE_PER_CHARACTER = 0.48;

/**
 * About how many lines this text takes when wrapped at `wide`, word by word, capped at `most`. For
 * placing what follows a wrapped label, which a Roku label does not report.
 */
export function wrappedLines(
  text: string,
  size: number,
  wide: number,
  most: number,
  wideOf?: (text: string, size: number) => number,
): number {
  const words = text.split(/\s+/).filter((w) => w !== "");
  if (words.length === 0) return 0;
  const proseWide = (s: string): number =>
    wideOf?.(s, size) ?? Math.round(s.replace(INVISIBLE, "").length * size * PROSE_PER_CHARACTER);
  let lines = 1;
  let used = 0;
  const space = proseWide(" ");
  for (const word of words) {
    const w = proseWide(word);
    if (used > 0 && used + space + w > wide) {
      lines += 1;
      used = w;
    } else {
      used += (used > 0 ? space : 0) + w;
    }
  }
  return Math.min(lines, most);
}

/** Where a sub-page of a title starts its name, how high its logo is, and the space before the facts. (`Episodes.kt`, `MoreLike.kt`) */
export const SUB_HEAD = { y: 70, logoHigh: 130, gap: 20, heading: 40 } as const;

/** Where the facts of a sub-page start: under the name, however many lines it takes, or under the logo. */
export function factsUnder(name: string | null, wide: number, most: number, scale: string): number {
  // A heading set all in capitals runs wider than the average word, and wraps sooner.
  const capitals = name !== null && name === name.toUpperCase() && name !== name.toLowerCase();
  const wideOf = capitals ? (text: string, size: number) => Math.round(text.length * size * PER_CAPITAL) : textWide;
  const high =
    name === null
      ? SUB_HEAD.logoHigh
      : wrappedLines(name, typeSize(SUB_NAME.size, scale), wide, most, wideOf) * SUB_NAME.line * typeFactor(scale);
  return SUB_HEAD.y + Math.round(high) + SUB_HEAD.gap;
}
