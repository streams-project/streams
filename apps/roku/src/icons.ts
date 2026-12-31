// The icons, by name, from the one set the whole project draws from (`platform/icons/icons.json`),
// plus pre-rasterized outlined Top 10 rank numerals (Roku `<label>` has no text stroke).
//
// `pkg:/` is how a path inside an app package is written, as Roku's own manifest examples show
// (verified 2026-11-12,
// https://developer.roku.com/dev/docs/rsg-sdk-standing-docs-core-concepts-manifest-manifest-processing).

/** The icons the screens in this folder draw. Every name is a key of `platform/icons/icons.json`. */
export const ICON = {
  search: "search",
  bell: "bell",
  play: "play",
  pause: "pause",
  plus: "plus",
  check: "check",
  checkTick: "check-tick",
  grid: "grid",
  episodes: "episodes",
  caretDown: "caret-down",
  thumbDown: "thumb-down",
  thumbDownFilled: "thumb-down-filled",
  thumbUp: "thumb-up",
  thumbUpFilled: "thumb-up-filled",
  love: "love",
  loveFilled: "love-filled",
  back: "back",
  restart: "restart",
  next: "next",
  speed: "speed",
  subtitles: "subtitles",
  gear: "gear",
  space: "space",
  globe: "globe",
  erase: "erase",
  shift: "shift",
  pencil: "pencil",
  locked: "locked",
  lockOpen: "lock-open",
  person: "person",
  face: "face",
  language: "language",
  question: "question",
  leave: "leave",
} as const;

/** The icons that point along the line of reading, so a right to left page has them turned. (`autoMirrored`) */
const TURNED: readonly string[] = [ICON.back, ICON.leave];

/** Where an icon sits inside the package. */
export function icon(name: string, rtl = false): string {
  return `pkg:/images/icons/${name}${rtl && TURNED.includes(name) ? "-rtl" : ""}.png`;
}

/**
 * Outlined Top 10 rank numeral bitmap (1..10), because Roku `<label>` cannot draw stroked text.
 * Matches `04-top10-row-1920x1080.jpg` (219 px tall, 5 px stroke) and follows `language.digits`.
 */
export function rankMark(rank: number, digits = "latn"): string | null {
  const whole = Math.trunc(rank);
  if (whole < 1 || whole > 10) return null;
  const prefix = digits === "arab" ? "arab-" : digits === "arabext" ? "arabext-" : "";
  return `pkg:/images/ranks/${prefix}${whole}.png`;
}

/**
 * The filled and plain icon of each rating, in the order the reactions row draws them.
 * (`apps/android/surfaces/tv/src/main/kotlin/streams/tv/title/Reactions.kt:22-26`)
 */
export const RATING_ICONS = [
  { plain: ICON.thumbDown, filled: ICON.thumbDownFilled },
  { plain: ICON.thumbUp, filled: ICON.thumbUpFilled },
  { plain: ICON.love, filled: ICON.loveFilled },
];
