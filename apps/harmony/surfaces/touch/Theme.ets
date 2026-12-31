// The brand's colours and corners. `brand.json` at the repository root is the source for both, as
// it is for `apps/android/surfaces/shared/src/main/kotlin/streams/shared/Theme.kt:16-21,51-60`,
// where `streams build android` writes them into `BuildConfig`.
//
// There is no generator for this family yet, so these are copied by hand from `brand.json` and the
// value is written beside each one. That is the one honest option: inventing a radius would put a
// number in this folder that no file in the project agrees with. What it costs is an open item in
// the note -- `streams build harmony` has to write this file, or these six numbers drift.
//
// NOT COMPILED. See ../../OPEN-QUESTIONS.md.
import { Seen } from '../../ports/Ports';

/**
 * Static Inter font family names instantiated from the brand's `inter.ttf` (one weight per file,
 * avoiding HarmonyOS Previewer's variable-font `fvar` glyph-ID fallback bug). Holds Latin-1
 * letters; languages with non-Latin-1 letters fall back to the system font (`''`), matching
 * Android `Root.kt:86`.
 */
export const BRAND_FONT_400: string = 'inter-400';
export const BRAND_FONT_500: string = 'inter-500';
export const BRAND_FONT_600: string = 'inter-600';
export const BRAND_FONT_700: string = 'inter-700';
export const BRAND_FONT_800: string = 'inter-800';
export const BRAND_FONT: string = BRAND_FONT_400;

let judgedWords: Record<string, string> | null = null;
let judgedOfflineWords: Record<string, string> | null = null;
let judgedRtl: boolean = false;
let judged: boolean = true;

/** Whether our own type has every letter these words use. Judged once per set of words, not per line drawn. */
function typeHolds(seen: Seen): boolean {
  const offline = seen.offlineWords ?? {};
  if (judgedWords !== seen.words || judgedOfflineWords !== offline || judgedRtl !== seen.rtl) {
    judgedWords = seen.words;
    judgedOfflineWords = offline;
    judgedRtl = seen.rtl;
    judged = lettersHeld(seen);
  }
  return judged;
}

function lettersHeld(seen: Seen): boolean {
  const book = Object.keys(seen.words).length > 0 ? seen.words : (seen.offlineWords ?? {});
  const keys = Object.keys(book);
  if (keys.length === 0) {
    return !seen.rtl;
  }
  for (const key of keys) {
    const value = book[key];
    for (let i = 0; i < value.length; i++) {
      const code = value.charCodeAt(i);
      if (code > 0xFF && (code < 0x2000 || code > 0x206F)) {
        return false;
      }
    }
  }
  return true;
}

export function brandFont(seen: Seen, weight: number = 400): string {
  if (!typeHolds(seen)) {
    return '';
  }
  if (weight >= 800) {
    return BRAND_FONT_800;
  }
  if (weight >= 700) {
    return BRAND_FONT_700;
  }
  if (weight >= 600) {
    return BRAND_FONT_600;
  }
  if (weight >= 500) {
    return BRAND_FONT_500;
  }
  return BRAND_FONT_400;
}

/**
 * `brand.json` `colors`. The names are that file's, not this surface's.
 *
 * Written as `#rrggbb`, which `ResourceColor` accepts. Where the Kotlin applies an alpha with
 * `Color.copy(alpha = ...)` this surface uses `.opacity()` on a node that has no children, which is
 * the same picture and needs no second colour format; the two gradients that need a per-stop alpha
 * use [argb], which is marked ASSUMED below.
 */
/** The ground of a phone's pages, `background_phone`. The website and the computers keep another. */
export const BACK: string = '#000000';
export const PLATE: string = '#181818';
export const RAISED: string = '#262626';
export const INK: string = '#ffffff';
export const MUTED: string = '#a3a3a3';
export const ACCENT: string = '#2f6bff';
export const JOIN: string = '#e5352b';
/** The floating bar's plate, a chosen place on it, and the plate of a sheet. */
export const BAR_FILL: string = '#2d2d2d';
export const BAR_CHOSEN: string = '#383838';
export const SHEET_FILL: string = '#2b2b2b';
export const BLACK: string = '#000000';

/**
 * `brand.json` `shape`. 999 means "as round as this thing is tall", which is why every call site
 * takes the smaller of the brand's radius and half the height, exactly as the Kotlin does
 * (`parts/BottomBar.kt:55-56`, `browse/Billboard.kt:203`, `browse/Header.kt:154`).
 */
export const CORNER_BUTTON: number = 999;
export const CORNER_CARD: number = 14;
export const CORNER_CHIP: number = 12;
export const CORNER_CHIP_END: number = 999;
export const CORNER_FIELD: number = 16;
export const CORNER_PANEL: number = 24;

/** The brand's radius, or half of this height, whichever is less. */
export function round(corner: number, high: number): number {
  const half = high / 2;
  return corner < half ? corner : half;
}

/**
 * A colour with an alpha, as `#aarrggbb`.
 *
 * ASSUMED, not verified: the ArkUI reference documents `ResourceColor` as taking a string colour
 * and the alpha-first `#aarrggbb` order is what every example of it uses, but no page was found
 * that states the order in so many words. It is used only where a gradient stop needs its own
 * alpha; everywhere else this surface uses `.opacity()`, which is verified. If the order is wrong
 * the two gradients come out the wrong colour and nothing else in this folder is affected.
 */
export function argb(rgb: string, alpha: number): string {
  const whole = Math.round(alpha * 255);
  const held = whole < 0 ? 0 : (whole > 255 ? 255 : whole);
  const two = held.toString(16);
  const pair = two.length < 2 ? '0' + two : two;
  return '#' + pair + rgb.substring(1);
}

// Greys the reference was measured at, each one the Kotlin's own constant. These are not in
// `brand.json`: they are what Netflix draws, read off the capture, and the Kotlin names them in the
// file that uses them.

/** The billboard's tag line. `browse/Billboard.kt:76`. */
export const TAG_INK: string = '#d4d4d1';
/** The billboard's second button over the tinted page. `browse/Billboard.kt:79` (at 0.9 alpha). */
export const SECOND_FILL: string = '#3a3f47';
/** The chip row's words. `browse/Header.kt:137` -- the reference's grey (191, 191, 190). */
export const CHIP_INK: string = '#bfbfbe';
/** The floating bar's idle words. `parts/BottomBar.kt:56`. */
export const BAR_IDLE_INK: string = '#c0c0c0';
/**
 * The gate's edit and action tiles, and the same grey the gate wears when no picture has been read
 * yet. `profiles/GateGrid.kt:44` and `profiles/GateTint.kt:39`, which are the same value in the
 * Kotlin too -- `Color(0xFF333333)` in both -- so it is one constant here and not two.
 */
export const TILE_GREY: string = '#333333';
/** The band behind the gate before a picture has been read. `profiles/GateTint.kt:34,55`. */
export const GATE_NEUTRAL_BAND: string = '#1a1a1a';
/** Before the billboard's colours are read, the page wears our blue, darkened. `browse/Home.kt:79-80`. */
export const FIRST_TINT: string = '#1a2a55';

/** The billboard's plate under its picture. `browse/Billboard.kt:119`. */
export const CARD_PLATE: string = '#181818';

/** Yellow subtitle text choice. `profiles/EditProfile.kt:1572`. */
export const SUBTITLE_YELLOW: string = '#ffff00';

/**
 * The eight fills of an age ticket and the dark ink on the light four. The mark's own and not the
 * brand's: a green ticket means the same thing in every app.
 * `apps/android/surfaces/shared/src/main/kotlin/streams/shared/AgeInk.kt:14-21`.
 */
export const TICKET_GREEN: string = '#00a826';
export const TICKET_YELLOW: string = '#f5a800';
export const TICKET_ORANGE: string = '#f05a1a';
export const TICKET_PINK: string = '#eb287f';
export const TICKET_RED: string = '#dc1420';
export const TICKET_DARK_RED: string = '#7f1d1d';
export const TICKET_BLUE: string = '#0060cf';
export const TICKET_GREY: string = '#6b6b72';
export const TICKET_INK: string = '#0b0b0c';
