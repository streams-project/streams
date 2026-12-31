// The three small parts more than one screen draws, as numbers and as plain functions.
//
// The facts line, the large button, and the marks on a tile. Each is drawn on at least two screens
// here - the facts line on the hero, under the open card and on a title's page - so each has one
// set of numbers, in one place, beside the line it was read from. `src/screens/Parts.tsx` draws
// them and holds no number of its own.
//
// **Where these belong.** `src/numbers.ts` is this surface's one home for a number, and these three
// blocks belong in it. That file was another agent's for this pass and is not edited here, so they
// sit in this one under the same rule: one home, each number beside the Kotlin or Java line it came
// from, nothing restated. Moving them is a cut and a paste, and nothing else in this folder has to
// change with them.
//
// A citation written `tv/...` is relative to `apps/android/surfaces/tv/src/main/`, where `kotlin/`
// holds the behaviour spec and `java/` holds the views that draw it today.

import type { AgeMark } from "./contract";
import { COLOUR } from "./numbers";
import { textWide } from "./type";
import { KEY, fill, say } from "./words";

/**
 * The eight semantic colours of a maturity ticket (`apps/android/surfaces/shared/.../AgeInk.kt`).
 * Each fill/ink pair meets >= 4.5:1 contrast across every surface.
 */
export interface AgeInk {
  readonly fill: string;
  readonly ink: string;
}

export const AGE_INK = {
  green: { fill: "0x00a826ff", ink: "0x0b0b0cff" },
  yellow: { fill: "0xf5a800ff", ink: "0x0b0b0cff" },
  orange: { fill: "0xf05a1aff", ink: "0x0b0b0cff" },
  pink: { fill: "0xeb287fff", ink: "0x0b0b0cff" },
  red: { fill: "0xdc1420ff", ink: "0xffffffff" },
  dark_red: { fill: "0x7f1d1dff", ink: "0xffffffff" },
  blue: { fill: "0x0060cfff", ink: "0xffffffff" },
  grey: { fill: "0x6b6b72ff", ink: "0xffffffff" },
} as const satisfies Record<string, AgeInk>;

/** Maturity ticket proportions from `AgeLabel.java` + `TicketPlate.kt` (`em = 20` beside 24 px facts). */
export const AGE_TICKET = {
  type: 20,
  before: 20,
  high: Math.round(20 * 1.7),
  minWide: Math.round(20 * 2.4),
  beside: Math.round(20 * 0.85),
  capWide: 10,
  corner: 2,
  rimShare: 55,
};

/**
 * Default profile face plate colour shared across every TV surface (`Face.kt:34`, `Face.swift:36`,
 * `paint.h:107-110`): `COLOUR.join` for kids profiles, `COLOUR.accent` for all other profiles.
 */
export function faceColour(person?: { kids?: boolean } | null): string {
  return person?.kids === true ? COLOUR.join : COLOUR.accent;
}

/** The corner of a face plate, a share of its side like the art it holds. */
export function faceRound(size: number): number {
  return Math.round(size * 0.16);
}

/** Chinese, Japanese and Korean letters, each as wide as the type is high. */
const WIDE_LETTER = /[\u1100-\u11ff\u3040-\u30ff\u3400-\u9fff\uac00-\ud7af]/;

/**
 * How wide the Kids plate on a face of `size` is. It follows the word, which runs from two letters
 * to eight among the languages, and stays inside the face. (`ProfileRow.kt`)
 */
export function kidsPlateWide(word: string, size: number): number {
  let drawn = 0;
  for (const letter of Array.from(word)) drawn += WIDE_LETTER.test(letter) ? 26 : 17;
  return Math.min(size - 8, drawn + 16);
}

/** The panel of letters. (`parts/Keyboard.kt`) */
export const LETTERS = {
  top: 302,
  wide: 722,
  high: 476,
  insetX: 30,
  insetY: 29,
  key: 63,
  step: 66,
  icon: 34,
  pillY: 356,
  pillHigh: 62,
  pillWide: 327,
  doneX: 331,
} as const;

/** The heading of a page and the line under it. (`PageHead.kt`) */
export const PAGE_HEAD = { y: 74, size: 44, helpY: 148, help: 30, wide: 1000 } as const;

/** The pages of a profile. (`Menu.kt`, `EditSteps.kt`, `PinPanel.kt`) */
export const PROFILE_PAGE = {
  menuY: 397,
  lineHigh: 63,
  lineStep: 69,
  ageX: 157,
  ageY: 690,
  /** Under a menu of five lines. */
  ageLowY: 750,
  ageWide: 900,
  doneY: 897,
  face: 194,
  pinTop: 180,
  lockTop: 240,
  nameUnderFace: 194 + 24,
  promptUnderFace: 194 + 24 + 66 + 14,
  boxesUnderPrompt: 194 + 24 + 66 + 14 + 48 + 36,
  boxesUnderName: 194 + 24 + 66 + 40,
  box: 96,
  boxGap: 16,
} as const;

/** The profile on the right of a page that changes it. (`ProfileCard.kt`) */
export const PROFILE_CARD = {
  face: 300,
  faceX: 1237,
  faceY: 336,
  textX: 1085,
  textY: 676,
  textWide: 600,
  underY: 748,
  small: 122,
  cornerY: 70,
  cornerWide: 702,
} as const;

/** The rows of pictures a profile can wear. (`PictureRows.kt`) */
export const PICTURES = {
  x: 395,
  y: 260,
  tile: 243,
  across: 270,
  down: 311,
  ahead: 6,
  rowsShown: 3,
} as const;

/** Fallback colours when only a raw certificate label arrives without a server-picked tone. */
export function ageInkOfLabel(label: string): AgeInk {
  switch (label.trim().toUpperCase()) {
    case "U":
    case "G":
    case "TV-Y":
    case "TV-G":
    case "ALL":
      return AGE_INK.green;
    case "PG":
    case "TV-PG":
    case "TV-Y7":
    case "TV-Y7-FV":
    case "8+":
      return AGE_INK.yellow;
    case "12":
    case "12A":
    case "PG-13":
    case "TV-14":
    case "12+":
      return AGE_INK.orange;
    case "15":
    case "15+":
      return AGE_INK.pink;
    case "18":
    case "R":
    case "TV-MA":
    case "16+":
    case "18+":
      return AGE_INK.red;
    case "NC-17":
      return AGE_INK.dark_red;
    case "R18":
      return AGE_INK.blue;
    default:
      return AGE_INK.grey;
  }
}

/** Paints the server-picked tone directly, falling back to the label only for unknown tones. */
export function ageInkOf(mark: AgeMark): AgeInk {
  switch (mark.tone) {
    case "green":
      return AGE_INK.green;
    case "yellow":
      return AGE_INK.yellow;
    case "orange":
      return AGE_INK.orange;
    case "pink":
      return AGE_INK.pink;
    case "red":
      return AGE_INK.red;
    case "dark_red":
      return AGE_INK.dark_red;
    case "blue":
      return AGE_INK.blue;
    case "grey":
      return AGE_INK.grey;
    default:
      return ageInkOfLabel(mark.label);
  }
}

/**
 * Resolves the `AgeMark` for a plain certificate label (such as the player's age card window),
 * reusing the title's server-picked tone when the label matches and otherwise leaving the tone
 * empty so `ageInkOf` resolves it through `ageInkOfLabel` — one colour mapping on every screen.
 */
export function ageMarkOf(label: string, detailAge?: AgeMark): AgeMark {
  const clean = label.trim();
  if (
    detailAge !== undefined &&
    detailAge.label.trim().toUpperCase() === clean.toUpperCase()
  ) {
    return detailAge;
  }
  return { label: clean, tone: "" };
}

/**
 * The line of facts: the size of a word, the dot between two of them, and the room each side of it.
 * (`java/streams/tv/parts/Facts.java:32-38`, which cites `kotlin/streams/tv/parts/Facts.kt:58,60`)
 */
export const FACTS = { size: 24, dot: 6, side: 14 };

/**
 * A mark on a tile: the gap between two of them, the room inside one, the size of its word, and how
 * black the plate behind it is, in hundredths.
 * (`java/streams/tv/parts/Badges.java:36-47`, which cites `kotlin/streams/tv/parts/Badge.kt:40-53`)
 */
export const BADGE = { gap: 8, across: 12, down: 4, size: 22, plate: 72 };

/**
 * A large button: how tall it is, the room each side of its word, its word's size, and the icon
 * beside it with the gap after it.
 * (`kotlin/streams/tv/parts/Pill.kt:44-51`, and the same 84 at `java/streams/tv/browse/HeroView.java:118`)
 */
export const PILL = { high: 84, inset: 46, size: 32, icon: 34, gap: 12 };

/** A share, in hundredths, as the two hex figures a Roku ends a colour with. */
function share(hundredths: number): string {
  return Math.round((hundredths / 100) * 255)
    .toString(16)
    .padStart(2, "0");
}

/**
 * A plate behind a word that sits over artwork: black at a share of itself, as a Roku writes a
 * colour (`0xrrggbbaa`). The share is the one thing written, so `Ink.black(72)` and this read the
 * same. (`java/streams/tv/parts/Badges.java:46-47`)
 */
export function black(hundredths: number): string {
  return `0x000000${share(hundredths)}`;
}

/**
 * A white edge or fill at a share of itself. White on this surface is the brand's text colour,
 * which is where `src/numbers.ts:198` already takes a focus ring's white from, so nothing here
 * names a colour of its own. (`java/streams/tv/browse/HeroView.java:70`, `Ink.white(28)`)
 */
export function white(hundredths: number): string {
  return `${COLOUR.text.slice(0, -2)}${share(hundredths)}`;
}

/** A colour of the brand at this many hundredths of its strength. */
export function seeThrough(colour: string, hundredths: number): string {
  return `${colour.slice(0, -2)}${share(hundredths)}`;
}

/**
 * How tall a badge comes to: its word plus the room above and below it. A plate drawn shorter than
 * its word clips it, so this is a derivation and never a number of its own.
 */
export function badgeHigh(): number {
  return BADGE.size + BADGE.down * 2;
}

/**
 * How wide a badge plate must be so the small bold face (24 high) never clips
 * short labels like "New" or "#4" or wide glyphs in any of the 18 interface languages.
 */
export function badgePlateWide(word: string, scale = "1"): number {
  const n = Number(scale);
  const factor = Number.isFinite(n) && n > 1 ? Math.min(n, 1.35) : 1;
  const fontPx = Math.max(BADGE.size, 24);
  return Math.round(textWide(word, fontPx) * 1.42 * factor) + 14 + BADGE.across * 2;
}

// ----------------------------------------------------------------------- Settings & Get Help layout

/** Settings layout matching `Settings.kt` and `Settings.swift`: boxless rows, white pill focus. */
export const SETTINGS_LAYOUT = {
  firstLine: 262,
  railX: 130 - 36, // SUB_EDGE - MENU_WORDS (`Menu.kt:33`)
  railWide: 480,
  railRowHigh: 63,
  railStep: 69, // 63 + 6 gap (`Menu.kt:43`)
  railWordsX: 36,
  paneX: 700,
  paneWide: 1080,
  rowHigh: 68,
  rowStep: 78, // `Settings.swift:5`
  rowInsetX: 32,
  valueWide: 380,
  rowsShown: 9, // 262 + 9 * 78 = 964: the page ends at 1020 (`Settings.kt`)
} as const;

/** The four columns of languages (`TickGrid.kt:25-46`) and the Cancel below them (`EditSteps.kt:253`). */
export const LANGUAGE_GRID = {
  columns: [212 - 90, 612 - 90, 1015 - 90, 1425 - 90],
  top: 293 - 31,
  step: 75,
  wide: 390,
  high: 63,
  tickX: 32,
  tick: 34,
  wordsX: 90,
  wordsWide: 276,
  cancelY: 900,
} as const;

/** Notifications full-width card layout matching `NoticesView.java` / `Spot.java` / `Spot.swift`. */
export const NOTIFICATIONS_LAYOUT = {
  headingY: 74,
  firstY: 203, // PageHead.under (178) + GAP (25)
  cardWide: 1920 - 2 * 130, // 1660
  stillWide: 459,
  stillHigh: 261,
  gap: 25,
  step: 261 + 25, // 286
  wordsAt: 459 + 25, // 484
  wordsWide: 1920 - 2 * 130 - (459 + 25) - 25, // 1151
  wordsTop: Math.round((261 - (30 + 25 + 44 + 25 + 30)) / 2), // 54
  visibleRows: 3,
} as const;

/** Unreachable-server screen layout matching `Lost.kt:101-139` and Apple `Lost.swift`. */
export const LOST_LAYOUT = {
  bodyWide: 1100,
  troubleY: 392,
  addressY: 524,
  buttonY: 604,
  buttonWide: 420,
} as const;

/** Get Help layout matching `GetHelp.kt` and `GetHelp.swift`: no surface box on the right pane. */
export const HELP_LAYOUT = {
  headingY: 60,
  railX: 130 - 36, // SUB_EDGE - MENU_WORDS (`Menu.kt:33`)
  railY: 136,
  railWide: 560,
  railRowHigh: 63,
  railStep: 69, // 63 + 6 gap (`Menu.kt:43`)
  railIconX: 33,
  railIcon: 34, // `Menu.kt`
  railWordsX: 90, // `Menu.kt:42`
  paneX: 720,
  paneY: 136,
  paneWide: 1040,
  hintWide: 900,
  factValue: 28,
  factHeadToValue: 48, // Android Material 3 48 ref-px line height (`GetHelp.kt:61`)
  factStep: 118, // 48 head + 48 value + 22 bottom padding (`GetHelp.kt:60-64`)
} as const;

export type HelpLineId =
  | "back"
  | "member"
  | "device"
  | "network"
  | "centre"
  | "settings"
  | "contact"
  | "check"
  | "reload"
  | "sign_out";

/**
 * The lines of Get Help for this viewer: Member and Sign Out need an account, and Settings is not
 * offered to a Kids profile (`GetHelp.kt:80-88`, `GetHelp.swift:90-97`).
 */
export function helpLinesOf(signedIn: boolean, kids: boolean): HelpLineId[] {
  const out: HelpLineId[] = ["back"];
  if (signedIn) out.push("member");
  out.push("device", "network", "centre");
  if (signedIn && !kids) out.push("settings");
  out.push("contact", "check", "reload");
  if (signedIn) out.push("sign_out");
  return out;
}

export interface HelpFact {
  readonly head: string;
  readonly value: string;
}

export type HelpPane =
  | { readonly kind: "empty" }
  | { readonly kind: "facts"; readonly facts: readonly HelpFact[] }
  | { readonly kind: "hint"; readonly text: string };

export interface HelpPaneInput {
  readonly words: Record<string, string>;
  readonly brand: string;
  readonly profileName: string;
  readonly accountEmail: string;
  readonly languageName: string;
  readonly appVersion: string;
  readonly software: string;
  readonly model: string;
  readonly server: string;
  readonly supportEmail: string;
  readonly checked: string | null;
}

/**
 * Right-pane content for Get Help (`GetHelp.kt:171-223`, `GetHelp.swift:155-186`): stacked bold
 * heading + muted value pairs for Member/Device/Network/Contact, plain hint copy for actions, and
 * nothing on Back — drawn directly on the page background without a surrounding card box.
 */
export function helpPaneOf(line: HelpLineId, input: HelpPaneInput): HelpPane {
  const w = input.words;
  switch (line) {
    case "member":
      return {
        kind: "facts",
        facts: [
          { head: say(w, KEY.helpProfileName), value: input.profileName },
          { head: say(w, KEY.helpAccountEmail), value: input.accountEmail },
          { head: say(w, KEY.helpLanguage), value: input.languageName },
        ],
      };
    case "device":
      return {
        kind: "facts",
        facts: [
          { head: say(w, KEY.helpAppVersion), value: input.appVersion },
          { head: say(w, KEY.helpSoftware), value: input.software },
          { head: say(w, KEY.helpModel), value: input.model },
        ],
      };
    case "network":
      return {
        kind: "facts",
        facts: [{ head: say(w, KEY.helpServer), value: input.server }],
      };
    case "centre":
      return { kind: "hint", text: say(w, KEY.helpCentreHint) };
    case "settings":
      return { kind: "hint", text: say(w, KEY.helpSettingsHint) };
    case "contact":
      if (input.supportEmail === "") {
        return { kind: "hint", text: say(w, KEY.helpContactNone) };
      }
      return {
        kind: "facts",
        facts: [{ head: fill(say(w, KEY.helpContactHint), "brand", input.brand), value: input.supportEmail }],
      };
    case "check":
      return { kind: "hint", text: input.checked ?? say(w, KEY.helpCheckHint) };
    case "reload":
      return { kind: "hint", text: fill(say(w, KEY.helpReloadHint), "brand", input.brand) };
    case "sign_out":
      return { kind: "hint", text: fill(say(w, KEY.helpSignOutHint), "brand", input.brand) };
    case "back":
      return { kind: "empty" };
  }
}
