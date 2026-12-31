// Every number this surface lays out with, each beside where it was taken from.
//
// The television surface measures in reference pixels on a 1920 by 1080 grid
// (`apps/android/surfaces/shared/src/main/kotlin/streams/shared/Measure.kt:9-12`: "the screen
// references measure 1920 by 1080"). A Roku app with `ui_resolutions=fhd` lays out on the same
// 1920 by 1080 grid, so every number below crosses unchanged, with no scale factor. That is the
// one piece of luck in this port.
//
// The rule from `apps/android/surfaces/tv/src/test/kotlin/streams/tv/NumbersTest.kt:20` holds
// here: a number is never asserted against itself. Each line says whether it is a measurement or a
// decision, and where it came from.
//
// A citation written `tv/...` is relative to `apps/android/surfaces/tv/src/main/kotlin/streams/`,
// and one written `NumbersTest.kt` is `apps/android/surfaces/tv/src/test/kotlin/streams/tv/`.
//
// The layout numbers are transcribed because there is nowhere else to take them from: the Kotlin
// holds them as `private const val` and the contract generates no layout values for any language.
// The brand's corners and colours are **not** transcribed - they are read from `brand.json` at the
// foot of this file, the same single source Android reads through `BuildConfig`.

import brand from "../../../brand.json";

/** The design grid. A Roku FHD app and the television surface share it. */
export const SCREEN_WIDE = 1920;
export const SCREEN_HIGH = 1080;

/**
 * The page margin, left and right. A decision, not a measurement: `NumbersTest.kt:238-239` records
 * the reference's own safe margin as 68 px at 1920 (`reference/netflix-on-the-tv.md:23`) and this project
 * choosing 72 in note 188. (`tv/app/Round.kt:50`)
 */
export const PAGE_EDGE = 72;

/** Pages without the top bar keep their words on this column. (`tv/app/Round.kt:53`) */
export const SUB_EDGE = 130;

/** A closed tile in a row. Measured. (`tv/browse/Rows.kt:61`) */
export const TILE_WIDE = 311;
export const TILE_HIGH = 504;

/**
 * The open card of the row that owns the screen. Measured:
 * `notes/netflix-reference/tv/raw/tv-geometry-1920x1080.json` `row_screen.focused_tile` is
 * 906 x 510, matched to 904 x 508 in `00-gaps.md` gap 9. (`tv/browse/Rows.kt:88` and its comment
 * at `Rows.kt:100-102`)
 */
export const CARD_WIDE = 904;
export const CARD_HIGH = 508;

/**
 * How far one tile is from the next along a row. Not a measurement: `NumbersTest.kt:85` says 328 is
 * 311 and 17 added up, so a tile resized without touching this would overlap.
 * (`tv/browse/Rows.kt:44`)
 */
export const STEP = TILE_WIDE + 17;

/**
 * Top 10 ranked rows keep the same 311 px tile and widen the gutter to 146 px (pitch 457) so an
 * outlined rank numeral sits before each tile (`reference/netflix-on-the-tv.md`, `Rows.swift:34-60`).
 */
export const RANKED_GUTTER = 146;
export const RANKED_STEP = TILE_WIDE + RANKED_GUTTER;
export const RANKED_LEAD = 199;
export const RANK_HIGH = 219;
export const RANK_GAP = 8;
/** The gutter, less the gap before the tile: the most a figure is wide. */
export const RANK_ROOM = RANKED_GUTTER - RANK_GAP;
/** How wide each figure's picture is, 1 to 10: its ink and nothing beside it. */
export const RANK_WIDE = [74, 112, 116, 124, 114, 117, 109, 118, 117, 138];
export const RANK_TOP = 204;

/** The open card's corner, at 1920. Where the row's posters sit. (`tv/browse/Rows.kt:87`) */
export const CARD_X = PAGE_EDGE;
export const CARD_Y = 200;

/** The closed posters of the open row sit two pixels lower than the card. (`tv/browse/Rows.kt:132-137`) */
export const POSTER_Y = 202;

/** The first poster after the open card. (`tv/browse/Rows.kt:137`) */
export const CARD_GUTTER = 19;
export const POSTER_AHEAD_X = PAGE_EDGE + CARD_WIDE + CARD_GUTTER;

/** The poster already passed, half off the left edge. (`tv/browse/Rows.kt:132`) */
export const POSTER_BEHIND_X = -264;

/** Continue Watching progress bar height and margin at the foot of a tile. */
export const PROGRESS_HIGH = 6;
export const PROGRESS_INSET = 16;

/** The open row's name, above its card. (`tv/browse/Rows.kt:128`) */
export const ROW_NAME_Y = 146;
export const ROW_NAME_SIZE = 32;

/** The title's facts and story under the open card. (`tv/browse/Rows.kt:143-153`) */
export const FACTS_Y = 728;
export const STORY_Y = 768;
export const STORY_WIDE = 1000;
export const STORY_SIZE = 30;
export const STORY_LINE = 39;
export const STORY_LINES = 3;

/** The name drawn on the open card, inset from its edges. (`tv/browse/Rows.kt:97-109`) */
export const CARD_NAME_SIZE = 44;
export const CARD_INSET = 24;
export const CARD_NAME_WIDE = CARD_WIDE - CARD_INSET * 2;
export const CARD_NAME_BOTTOM = 16;
export const CARD_BADGE_BOTTOM = 78;

/** The shade at the foot of the open card, and the ring that says it is open. (`tv/browse/Rows.kt:96,110`) */
export const CARD_FOOT_HIGH = 200;
export const FOCUS_RING = 3;

/** A closed tile's badges sit this far inside it. (`tv/browse/Rows.kt:64`) */
export const TILE_BADGE_INSET = 12;

/**
 * The next row, dim, cut by the screen's foot. The two values are the row with a card above it and
 * the row with the hero above it. (`tv/browse/Rows.kt:164-175`)
 */
export const NEXT_ROW_NAME_Y = { underCard: 944, underHero: 946 };
export const NEXT_ROW_TOP = { underCard: 998, underHero: 1001 };

/** How many posters each row draws. (`tv/browse/Rows.kt:45-46`) */
export const AHEAD = 5;
export const NEXT_POSTERS = 6;

/** How long a move takes. (`tv/browse/Rows.kt:47-48`, `tv/browse/Browse.kt:42-43`) */
export const SLIDE_MS = 240;
export const FADE_MS = 200;
export const RISE = 810;
export const RISE_MS = 320;

/**
 * The curve every move on the rows page uses, as four control values.
 * (`tv/browse/Rows.kt:51`: `CubicBezierEasing(0.22f, 0.61f, 0.2f, 1f)`)
 */
export const GLIDE = [0.22, 0.61, 0.2, 1] as const;

/**
 * How many rows past the focused one the page keeps in hand. This surface's own prefetch margin,
 * not a Netflix measurement. (`tv/browse/Browse.kt:45-53`)
 */
export const REACH = 2;

/**
 * How long this app waits for the page it is on before it says, on screen, that it cannot reach
 * its server.
 *
 * Taken from the television's own derivation and not chosen again:
 * `apps/android/surfaces/tv/src/main/kotlin/streams/tv/app/Lost.kt:44` is
 * `2 * (WAIT_AT_MOST * 1000)`, and `WAIT_AT_MOST` is `8f` seconds
 * (`tv/app/Opening.kt:66`). The reasoning there is that the server gets as long with the viewer
 * watching as it got behind the opening. This folder has no opening, so the number crosses as a
 * number and the derivation does not: 16 seconds is what the television waits, and a second
 * surface waiting a different length for the same server would be a difference nobody chose.
 *
 * It is a ceiling and rarely the wait. `src/host.ts` says lost the moment a read fails, which is
 * what a refused connection and a wrong address both look like; this is only for the server that
 * accepts a connection and never answers.
 */
export const LOST_MS = 2 * 8 * 1000;

/**
 * How long one request may take. This surface's own number: the Android `Call` carries a deadline
 * the core chose per effect (`ports/Ports.kt:24`) and there is no core here to choose one.
 *
 * Under `LOST_MS`, deliberately, so a request that is going nowhere ends and is seen to end before
 * the screen that is waiting on it gives up: a wait that outlived the giving-up would leave a
 * screen that says it is lost and then quietly fills in behind the words.
 */
export const ASK_MS = 10 * 1000;

/** The top bar: its centre line, the height of its round parts, and the face. (`tv/browse/TopBar.kt:37-39`) */
export const BAR_MID = 68;
export const BAR_HIGH = 64;
export const FACE = 48;
export const BAR_CARET = 22;
export const BAR_COUNT_HIGH = BAR_HIGH / 2;

/** Where search and the tabs start, and the gap between tabs. (`tv/browse/TopBar.kt:91,111,114`) */
export const SEARCH_X = 539;
export const TABS_X = 609;
export const TAB_GAP = 8;
export const TAB_SIZE = 26;
export const TAB_INSET = 32;

/** The mark at the far end of the bar. (`tv/browse/TopBar.kt:117`) */
export const MARK_X = SCREEN_WIDE - PAGE_EDGE - BAR_HIGH;
/** The notifications bell: one round part and one tab gap before the mark (`BarView.java:68-74`). */
export const BELL_X = MARK_X - TAB_GAP - BAR_HIGH;

/** How many tabs fit the bar. Genres live on their own pages. (`tv/browse/TopBar.kt:42`) */
export const TAB_LIMIT = 6;

/** The title page. (`tv/title/TitlePage.kt:196-229`) */
export const TITLE_LOGO = { x: PAGE_EDGE, y: 26, wide: 900, high: 200, maxWide: 600, maxHigh: 200 };
/** Open card logo box scaled proportionally from the hero logo box (`Rows.swift:25-26`). */
export const OPEN_MARK_WIDE = Math.round((TITLE_LOGO.maxWide * CARD_WIDE) / (SCREEN_WIDE - PAGE_EDGE * 2));
export const OPEN_MARK_HIGH = Math.round((TITLE_LOGO.maxHigh * CARD_WIDE) / (SCREEN_WIDE - PAGE_EDGE * 2));
export const TITLE_NAME_SIZE = 76;
export const TITLE_NAME_LINE = 84;
/** The name at the start of the two pages under a title. (`Episodes.kt`, `MoreLike.kt`) */
export const SUB_NAME = { size: 56, line: 62 };
export const TITLE_FACTS_Y = 244;
export const TITLE_STORY = { y: 300, wide: 820, size: 28, line: 38, lines: 3 };
/** The cast and makers lines under the story: the gap above them and their line height. (`TitlePage.kt` CREDITS_*) */
export const TITLE_CREDITS = { gap: 10, size: 22, line: 30 };
/** The reactions sit over the menu icons: both centre on 122. (`tv/title/TitlePage.kt:227-228`) */
export const TITLE_REACTIONS = { x: PAGE_EDGE + 18, y: 504 };
export const TITLE_MENU = { y: 581, wide: 570 };

/** A line of a menu with icons: its height, the space to the next, its icon and its words. (`Menu.kt`) */
export const MENU_LINE = { high: 63, gap: 6, iconX: 33, icon: 34, wordsX: 90, wordsEnd: 24 } as const;

/** The word over the reaction the remote is on, and the point under it. (`Reactions.kt`) */
export const REACTION_TIP = { high: 46, above: 66, inset: 22, size: 24, pointWide: 16, pointHigh: 9 } as const;

/**
 * Where that word and its point stand over the middle of a reaction. The word never starts before
 * the page's own edge, and the point stays under the straight part of it. Turned round with the page.
 */
export function tipPlaces(middle: number, wide: number, rtl: boolean): { x: number; point: number } {
  const { pointWide } = REACTION_TIP;
  const from = rtl ? SCREEN_WIDE - middle : middle;
  const x = Math.max(PAGE_EDGE, Math.round(from - wide / 2));
  const point = Math.min(x + wide - pointWide * 2, Math.max(x + pointWide, Math.round(from - pointWide / 2)));
  return { x: across(x, wide, rtl, SCREEN_WIDE), point: across(point, pointWide, rtl, SCREEN_WIDE) };
}

/** How much larger a corner is on a television than on a phone. (`tv/app/Round.kt:17-20`) */
const TV_SCALE = 1.5;

function tv(unit: number): number {
  return Math.round(unit * TV_SCALE);
}

/**
 * The brand's corners on a television, in reference pixels: the brand's own unit times 1.5. The
 * units come from `brand.json`, as they do on Android through `BuildConfig`
 * (`apps/android/surfaces/shared/src/main/kotlin/streams/shared/Theme.kt:51-60`), so `brand.json`
 * changes them all at once and no radius is written twice. (`tv/app/Round.kt:22-47`)
 */
export const ROUND = {
  /** RSG needs a realizable pixel radius. A full pill ends at the centre of its height. */
  button: (height: number) => Math.min(tv(brand.shape.button_radius), height / 2),
  compact: tv(brand.shape.card_radius_compact),
  /** Posters, stills, episode pictures, the picture grid. */
  card: tv(brand.shape.card_radius),
  /** The hero, the landing cards, menus, panels. */
  panel: tv(brand.shape.panel_radius),
  /** Fields, boxes of text, the code plate, PIN boxes. */
  field: tv(brand.shape.field_radius),
  /** Keys and letters: smaller than a field. (`Round.kt:37`, integer arithmetic) */
  key: Math.trunc((tv(brand.shape.field_radius) * 2) / 3),
  /** Badges and small labels. (`Round.kt:40`) */
  chip: Math.trunc(tv(brand.shape.chip_radius) / 2),
};

/** `#rrggbb` as a Roku takes it: `0xrrggbbaa`. */
function colour(hex: string, alpha = "ff"): string {
  return `0x${hex.replace("#", "")}${alpha}`;
}

/**
 * The brand's colours, from `brand.json` `colors`, in the form Roku writes them. Roku's own example
 * writes a colour this way (verified 2026-11-12,
 * https://developer.roku.com/dev/docs/rsg-sdk-usefocusable: `color={... "0x0055DDFF" ...}`).
 */
export const COLOUR = {
  background: colour(brand.colors.background),
  surface: colour(brand.colors.surface),
  raised: colour(brand.colors.raised),
  text: colour(brand.colors.text),
  muted: colour(brand.colors.muted),
  accent: colour(brand.colors.accent),
  join: colour(brand.colors.join),
  /** The open card's ring, and a focused tab's fill. */
  focus: colour(brand.colors.text),
  /** A tab that is the page but not where the remote is: the Kotlin's white at 0.16. (`TopBar.kt:48`) */
  tabHere: colour(brand.colors.text, "29"),
  /** Nothing at all. A Rectangle with no fill. */
  none: "0x00000000",
};

/**
 * Where a thing `wide` across, placed `x` from the start of the line, sits from the left edge of a
 * frame `frame` wide. On a left to right page that is `x` itself; on a right to left page it turns
 * about the middle of the frame (`LayoutDirection.Rtl`, `tv/app/Round.kt:57-59`).
 */
export function across(x: number, wide: number, rtl: boolean, frame: number = SCREEN_WIDE): number {
  return rtl ? frame - x - wide : x;
}

/** The side a block of words keeps to: the start of the line. */
export function lineStart(rtl: boolean): "left" | "right" {
  return rtl ? "right" : "left";
}

/**
 * Where each of a line of things starts from the left of the line, when they are laid one after
 * another in reading order.
 */
export function alongLine(at: number[], wides: number[], total: number, rtl: boolean): number[] {
  return at.map((x, index) => across(x, wides[index] ?? 0, rtl, total));
}

/** A tile in a row and where its left edge sits on the page. */
export interface Placed {
  index: number;
  x: number;
  /** Outlined rank numeral x coordinate on ranked (Top 10) rows. */
  rankX?: number;
}

/** Every place the open row draws, from the left edge of the screen. (`Rows.kt:114-156`, `Rows.swift:225-260`) */
export interface OpenRowPlaces {
  /** The row's name, the facts and the story all start on this column and keep to `side`. */
  words: { x: number; wide: number; side: "left" | "right" };
  /** The tile before the open one, mostly off the screen, or null on the first tile. */
  behind: Placed | null;
  /** The open card's left edge. */
  card: number;
  /** The open card's rank numeral left edge when `ranked` is true, else null. */
  cardRankX: number | null;
  /** The tiles after the open one, in reading order. */
  ahead: Placed[];
  /** The story's left edge; it is `STORY_WIDE` across. */
  story: number;
  /** Leading edge of facts/synopsis in LTR coordinates (`PAGE_EDGE` normal, `RANKED_LEAD` Top 10). */
  factsX: number;
}

/**
 * The open row on either page. On a left to right page every number is the Kotlin's (or `Rows.swift`
 * for Top 10 ranked rows); on a right to left page each one is that number turned about the screen's
 * middle, so the open card sits at the right edge, the tiles still to come run leftwards from it and
 * the one just passed hangs off the right edge.
 */
export function openRowPlaces(
  count: number,
  at: number,
  rtl: boolean,
  ranked = false,
  aheadLimit = AHEAD,
): OpenRowPlaces {
  const open = Math.max(0, Math.min(at, count - 1));
  const lead = ranked ? RANKED_LEAD : CARD_X;
  const pitch = ranked ? RANKED_STEP : STEP;
  const aheadStart = ranked ? lead + CARD_WIDE + RANKED_GUTTER : POSTER_AHEAD_X;
  const behindRaw = ranked ? lead - pitch - 8 : POSTER_BEHIND_X;
  const rankOfX = (rawTileX: number): number =>
    across(rawTileX - RANK_GAP - RANK_ROOM, RANK_ROOM, rtl);

  const ahead: Placed[] = [];
  const aheadEnd = Math.min(count, open + 1 + aheadLimit);
  for (let index = open + 1; index < aheadEnd; index++) {
    const rawX = aheadStart + (index - 1 - open) * pitch;
    const item: Placed = { index, x: across(rawX, TILE_WIDE, rtl) };
    if (ranked) item.rankX = rankOfX(rawX);
    ahead.push(item);
  }
  let behind: Placed | null = null;
  if (open > 0) {
    behind = { index: open - 1, x: across(behindRaw, TILE_WIDE, rtl) };
    if (ranked) behind.rankX = rankOfX(behindRaw);
  }
  return {
    words: { x: PAGE_EDGE, wide: SCREEN_WIDE - PAGE_EDGE * 2, side: lineStart(rtl) },
    behind,
    card: across(lead, CARD_WIDE, rtl),
    cardRankX: ranked ? rankOfX(lead) : null,
    ahead,
    story: across(lead, STORY_WIDE, rtl),
    factsX: lead,
  };
}

/** Where a figure's picture starts in its room: it ends at the side its tile stands on. */
export function rankPicture(rank: number, room: number, rtl: boolean): { x: number; wide: number } {
  const wide = RANK_WIDE[Math.trunc(rank) - 1] ?? RANK_ROOM;
  return { x: rtl ? room : room + RANK_ROOM - wide, wide };
}

/** The dim row under the open one: the kept tile first, the one before it at the edge. (`Rows.kt:158-178`) */
export function nextRowPlaces(
  count: number,
  at: number,
  shown: number,
  rtl: boolean,
  ranked = false,
): { behind: Placed | null; tiles: Placed[] } {
  const lead = ranked ? RANKED_LEAD : PAGE_EDGE;
  const pitch = ranked ? RANKED_STEP : STEP;
  const rankOfX = (rawTileX: number): number =>
    across(rawTileX - RANK_GAP - RANK_ROOM, RANK_ROOM, rtl);

  const tiles: Placed[] = [];
  for (let index = at; index < Math.min(count, at + shown); index++) {
    const rawX = lead + (index - at) * pitch;
    const item: Placed = { index, x: across(rawX, TILE_WIDE, rtl) };
    if (ranked) item.rankX = rankOfX(rawX);
    tiles.push(item);
  }
  let behind: Placed | null = null;
  if (at > 0 && at - 1 < count) {
    const rawBehind = lead - pitch;
    behind = { index: at - 1, x: across(rawBehind, TILE_WIDE, rtl) };
    if (ranked) behind.rankX = rankOfX(rawBehind);
  }
  return { behind, tiles };
}
