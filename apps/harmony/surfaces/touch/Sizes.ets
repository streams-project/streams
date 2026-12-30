// Every measured number this surface lays out with, and nothing else.
//
// Not one of them was chosen here. Each carries the file and line of the Kotlin that holds it, and
// that Kotlin in turn carries where it was measured -- the Netflix reference folder in the project's
// notes, outside this repository. A number with no citation below is a number this surface may not
// draw with, and `surfaces/touch/README.md` says so.
//
// ArkUI's unit is `vp`, and "This unit is used for values whose unit is not specified"
// (`ts-pixel-units`), so a bare number here is a vp. `Length` is documented as
// `string | number | Resource` where a number's "default unit is vp" (`ts-types`). Whether a vp is
// the same size as Android's dp is ASSUMED, not verified: no HarmonyOS page mentions dp or Android,
// and both are defined as a density-scaled reference unit. If it turns out not to be, every number
// below scales by one factor and this is the one file that changes.
//
// NOT COMPILED. See ../../OPEN-QUESTIONS.md.
import {
  P_BAR_HEIGHT, P_BAR_ITEM_GAP, P_BAR_ITEM_HEIGHT, P_BAR_ITEM_WIDTH, P_BAR_ITEM_WIDTH_NARROW,
  P_BAR_LABEL_SIZE, P_BAR_LIFT, P_BAR_PAD_X, P_BAR_ROOM, P_BILLBOARD_BUTTON_GAP,
  P_BILLBOARD_BUTTON_HEIGHT, P_BILLBOARD_BUTTON_ICON, P_BILLBOARD_BUTTON_ICON_GAP,
  P_BILLBOARD_BUTTON_TEXT_SIZE, P_BILLBOARD_RATIO, P_BILLBOARD_SHARE, P_BILLBOARD_SIDE,
  P_CHIP_HEIGHT, P_CHIP_OUTLINE_HEIGHT, P_CHIP_ROW_HEIGHT, P_CONTINUE_DIVIDER_HEIGHT,
  P_CONTINUE_DIVIDER_WIDTH, P_CONTINUE_FOOT_HEIGHT, P_CONTINUE_ICON_INFO, P_CONTINUE_ICON_MORE,
  P_CONTINUE_PLAY_DISC, P_CONTINUE_PLAY_ICON, P_CONTINUE_PROGRESS_PAD_TOP,
  P_CONTINUE_PROGRESS_PAD_X, P_DOWNLOADS_CARD_EDGE, P_DOWNLOADS_CARD_GAP,
  P_DOWNLOADS_CARD_GAP_BELOW, P_DOWNLOADS_CARD_HELP_SIZE, P_DOWNLOADS_CARD_ICON,
  P_DOWNLOADS_CARD_ICON_GAP, P_DOWNLOADS_CARD_PAD_X, P_DOWNLOADS_CARD_PAD_Y,
  P_DOWNLOADS_CARD_TITLE_SIZE, P_EPISODE_LENGTH_SIZE, P_EPISODE_OVERVIEW_LINE,
  P_EPISODE_OVERVIEW_SIZE, P_EPISODE_OVERVIEW_TOP, P_EPISODE_TITLE_SIZE, P_LIKED_SHARE_GAP,
  P_LIKED_SHARE_HEIGHT, P_LIKED_SHARE_ICON, P_LIKED_SHARE_TEXT_SIZE, P_MINE_AVATAR_CORNER,
  P_MINE_AVATAR_SIZE, P_MINE_CARET_GAP, P_MINE_CARET_SIZE, P_MINE_HEADER_EDGE, P_MINE_HEADER_GAP,
  P_ROW_EDGE, P_ROW_SEE_ALL_GAP, P_ROW_SEE_ALL_ICON, P_ROW_SEE_ALL_SIZE, P_SEARCH_CHIP_GAP,
  P_SEARCH_CHIP_HEIGHT, P_SEARCH_CHIP_PAD_X, P_SEARCH_CHIP_TEXT_SIZE, P_SEARCH_FIELD_SIZE,
  P_SEARCH_HEADING_BOTTOM, P_SEARCH_HEADING_HEIGHT, P_SEARCH_HEADING_TOP, P_SEARCH_ICON_GAP,
  P_SEARCH_ICON_SIZE, P_SEARCH_PLAY_ICON, P_SEARCH_PLAY_RING, P_SEARCH_PLAY_STROKE,
  P_SEARCH_ROW_GAP, P_SEARCH_ROW_HEIGHT, P_SEARCH_THUMB_GAP, P_SEARCH_THUMB_WIDTH,
  P_SEARCH_TITLE_SIZE, P_SEASON_CHIP_TEXT_SIZE, P_TILE_GAP, P_TILE_HEIGHT, P_TILE_WIDTH,
  P_TITLE_BAR_HEIGHT, P_TITLE_BUTTON_TOP, P_TITLE_CREDITS_LINE, P_TITLE_CREDITS_SIZE,
  P_TITLE_CREDITS_TOP, P_TITLE_EDGE, P_TITLE_MADE_BY_TOP, P_TITLE_NAME_LINE, P_TITLE_NAME_SIZE,
  P_TITLE_SYNOPSIS_TOP, P_TITLE_TAB_BAR_HEIGHT, P_TITLE_TAB_HEIGHT, P_TITLE_TAB_PAD_X,
  P_TITLE_TAB_TEXT_SIZE, P_TOP_BAR_BADGE_MIN, P_TOP_BAR_HEIGHT,
  P_GENRES_WIDTH, P_GENRES_EDGE, P_GENRES_EDGE_HOME, P_GENRES_LINE, P_GENRES_PAD, P_GENRES_TEXT_SIZE,
} from './PhoneTokens';

/**
 * The width a screen has to work with, by class, never by device name: compact phones, medium
 * (large phones on their side, small tablets), expanded tablets. Every page states its layout per
 * class. The three classes and their two breakpoints are
 * `apps/android/surfaces/phone/src/main/kotlin/streams/phone/app/Sizes.kt:11-22`, which that file
 * says equal `Sizes.swift`.
 */
export enum WidthClass {
  COMPACT = 'compact',
  MEDIUM = 'medium',
  EXPANDED = 'expanded',
}

/** The class of a window this wide. `Sizes.kt:15-22`. */
export function widthClass(wide: number): WidthClass {
  if (wide < 600) {
    return WidthClass.COMPACT;
  }
  if (wide < 840) {
    return WidthClass.MEDIUM;
  }
  return WidthClass.EXPANDED;
}

/** The side margin of a page: 12 on a phone, wider on tablets. `Sizes.kt:26-30`. */
export function pageEdge(wide: number): number {
  const which = widthClass(wide);
  if (which === WidthClass.COMPACT) {
    return 12;
  }
  if (which === WidthClass.MEDIUM) {
    return 24;
  }
  return 40;
}

/**
 * A tile, every row the same: `browse/Rows.kt:84-85`, measured 2026-11-11 with `uiautomator`, where
 * "row 1 reads 305 x 427 px like every row after it: the first row is not taller". 119 x 166.6 is
 * 5 : 7, and it replaced a 184.6 x 369.2 panel the first row used to draw.
 */
export const TILE_WIDE: number = P_TILE_WIDTH;
export const TILE_HIGH: number = P_TILE_HEIGHT;

/** Between tiles, and the row's start from the screen's edge. `browse/Rows.kt:88-89`. */
export const TILE_GAP: number = P_TILE_GAP;
export const ROW_START: number = P_ROW_EDGE;

/** The pitch of one tile along a row: the tile and the gap after it. `browse/Empty.kt:79-81`. */
export const TILE_PITCH: number = TILE_WIDE + TILE_GAP;

/** The picture of a Continue Watching tile, matching the reference's standard tile height. `browse/Rows.kt:92`. */
export const CONTINUE_HIGH: number = P_TILE_HEIGHT;

/** The control strip under a Continue tile's art, play disc, divider, and icons. */
export const CONTINUE_STRIP_HIGH: number = P_CONTINUE_FOOT_HEIGHT;
export const CONTINUE_PLAY_DISC: number = P_CONTINUE_PLAY_DISC;
export const CONTINUE_PLAY_ICON: number = P_CONTINUE_PLAY_ICON;
export const CONTINUE_PROGRESS_PAD_X: number = P_CONTINUE_PROGRESS_PAD_X;
export const CONTINUE_PROGRESS_PAD_TOP: number = P_CONTINUE_PROGRESS_PAD_TOP;
export const CONTINUE_ICON_INFO: number = P_CONTINUE_ICON_INFO;
export const CONTINUE_ICON_MORE: number = P_CONTINUE_ICON_MORE;
export const CONTINUE_DIVIDER_WIDE: number = P_CONTINUE_DIVIDER_WIDTH;
export const CONTINUE_DIVIDER_HIGH: number = P_CONTINUE_DIVIDER_HEIGHT;

/** Liked tile Share foot (`mine/Mine.kt`, `browse/Rows.kt`, capture 161208). */
export const LIKED_SHARE_HIGH: number = P_LIKED_SHARE_HEIGHT;
export const LIKED_SHARE_ICON: number = P_LIKED_SHARE_ICON;
export const LIKED_SHARE_GAP: number = P_LIKED_SHARE_GAP;
export const LIKED_SHARE_TYPE: number = P_LIKED_SHARE_TEXT_SIZE;

/** Trailing "See All >" link on My List row header. */
export const ROW_SEE_ALL_TYPE: number = P_ROW_SEE_ALL_SIZE;
export const ROW_SEE_ALL_GAP: number = P_ROW_SEE_ALL_GAP;
export const ROW_SEE_ALL_ICON: number = P_ROW_SEE_ALL_ICON;

/** A row's name box, and the gap from the name to the tiles and from the tiles to the next row. `browse/Rows.kt:152,186,146`. */
export const ROW_NAME_HIGH: number = 34;
export const ROW_NAME_GAP: number = 4;
export const ROW_GAP: number = 12;

/** A row's name: 18, bold. `browse/Rows.kt:169-170`. */
export const ROW_NAME_TYPE: number = 18;

/** Pictures read ahead of the last tile on screen. `browse/Rows.kt:95`. */
export const WARM_AHEAD: number = 6;

/**
 * Rows read ahead of the viewer, vertically. `browse/Paging.kt:41`, which records that the number
 * is BORROWED: "The two-screen trigger is measured on the reference's *web* page, not its phone".
 * The phone column of that line records only that 23 rows arrive progressively.
 */
export const ROWS_AHEAD: number = 9;

/**
 * Titles read ahead of the viewer, sideways. `browse/Paging.kt:47`: a row shows 3.29 tiles, so two
 * rows' worth of travel is 6.6 tiles, so seven. Netflix's own sideways trigger has not been measured.
 */
export const TILES_AHEAD: number = 7;

/** The top bar's height, and the chip row's. `browse/Header.kt:46-47` (reference: 51.9 and 73.4). */
export const TOP_BAR: number = P_TOP_BAR_HEIGHT;
export const NOTICE_BAR: number = P_TOP_BAR_HEIGHT;
export const CHIP_ROW: number = P_CHIP_ROW_HEIGHT;

/** A chip, and a chip that stands alone as an outline. `browse/Header.kt:48-49`. */
export const CHIP_HIGH: number = P_CHIP_HEIGHT;
export const OUTLINE_HIGH: number = P_CHIP_OUTLINE_HEIGHT;

/** The chip row: chips 6 apart, 16 in from each end, words 15 medium. `browse/Header.kt:157,159,207-208`. */
export const CHIP_GAP: number = 6;
export const CHIP_EDGE: number = 16;
export const CHIP_PAD: number = 16;
export const CHIP_TYPE: number = 15;

/** The top bar: a 48 box 4 in, the page's name at 24 bold. `browse/Header.kt:73,94-95`. */
export const BAR_BOX: number = 48;
export const BAR_BOX_EDGE: number = 4;
export const BAR_ICON: number = 24;
export const PAGE_NAME_TYPE: number = 24;
/** The name stands 16 further in beside a back arrow (reference: 68). `browse/Header.kt:94`. */
export const BACK_NAME_GAP: number = 16;
/** The brand's mark inside that box. `browse/Header.kt:87`. */
export const MARK: number = 30;

/** The billboard card: 0.712 wide for every 1 high, 20 in from each side. `browse/Billboard.kt:55-56`. */
export const CARD_RATIO: number = P_BILLBOARD_RATIO;
export const CARD_SIDE: number = P_BILLBOARD_SIDE;

/**
 * How much of the screen's height the billboard takes.
 *
 * `browse/Billboard.kt:58-73`, derived there and not measured directly: "On the reference phone the
 * card is 381.7 x 536.2 dp on a 936.6 dp screen, which is 536.2 / 936.6 = 0.572, and that is what
 * leaves the billboard and exactly one row on the first screen". That Kotlin also records that this
 * is the one number it carries across rather than reading off the reference, because no Netflix
 * tablet has been measured, and that a phone reaches the share by filling its width while a wide
 * screen has its height capped at it instead -- measured on a 1280 x 800 tablet, filling the width
 * made the card 218 percent of the screen.
 */
export const CARD_SHARE: number = P_BILLBOARD_SHARE;

/** Inside the billboard: 16 in, 14 up from the bottom, the logo 70 percent wide within 108. `browse/Billboard.kt:141,149`. */
export const CARD_PAD: number = 16;
export const CARD_BOTTOM: number = 14;
export const CARD_LOGO_SHARE: number = 0.7;
export const CARD_LOGO_HIGH: number = 108;

/** The billboard's two buttons: 48 high, 16 apart, words 16 bold, icon 22. */
export const WIDE_BUTTON_HIGH: number = P_BILLBOARD_BUTTON_HEIGHT;
export const WIDE_BUTTON_GAP: number = P_BILLBOARD_BUTTON_GAP;
export const WIDE_BUTTON_TYPE: number = P_BILLBOARD_BUTTON_TEXT_SIZE;
export const WIDE_BUTTON_ICON: number = P_BILLBOARD_BUTTON_ICON;

/** The billboard's name when it has no logo, and its tag line. `browse/Billboard.kt:156,163-164,192`. */
export const CARD_NAME_TYPE: number = 34;
export const CARD_TAGS_TYPE: number = 14;
export const CARD_TAGS_MOST: number = 4;
export const CARD_LOGO_GAP: number = 16;
export const CARD_TAGS_GAP: number = 14;

/** The page's tinted top, behind the header, fading to black. `browse/Home.kt:175` and `browse/Ambient.kt:35-38`. */
export const TINT_HIGH: number = 640;
export const HEADER_CLEAR: number = 52;
export const HEADER_BLACK: number = 200;
export const COLOUR_WHOLE: number = 120;
export const COLOUR_GONE: number = 520;

/** The floating bar at the foot of a page. `parts/BottomBar.kt`. */
export const BAR_HIGH: number = P_BAR_HEIGHT;
export const BAR_PAD: number = P_BAR_PAD_X;
export const BAR_ITEM_HIGH: number = P_BAR_ITEM_HEIGHT;
export const BAR_ITEM_WIDE: number = P_BAR_ITEM_WIDTH;
export const BAR_ITEM_WIDE_NARROW: number = P_BAR_ITEM_WIDTH_NARROW;
export const BAR_ITEM_GAP: number = P_BAR_ITEM_GAP;
/** Narrower once the server offers a fifth place. `parts/BottomBar.kt:57`. */
export const BAR_ITEM_WIDE_FULL: number = 58;
export const BAR_ITEM_PAD: number = 6;
export const BAR_FACE: number = 24;
export const BAR_WORD_TYPE: number = P_BAR_LABEL_SIZE;
export const BAR_WORD_GAP: number = 2;
/** The bar's own lift off the foot of the page, fade pad above it, and the room a page leaves for it. `browse/Home.kt:245,305,177`. */
export const BAR_LIFT: number = P_BAR_LIFT;
export const BAR_FADE_TOP: number = 16;
export const BAR_ROOM: number = P_BAR_ROOM;

/** Rows a phone screen holds: 936.6 of screen over a 217.0 row pitch is 4.3. `browse/Empty.kt:35-36`. */
export const WAITING_ROWS: number = 4;

/**
 * The placeholder name bar, measured off the reference capture itself. `browse/Empty.kt:38-45`:
 * "`netflix-reference/phone/02-home-scrolled-placeholders.png`, 1080 x 2400 at 2.5625 px/dp: the
 * bar runs y 1543-1621, which is 79 px, and x 31-1048, which starts and ends on the row's own
 * 12.1 dp gutter. So it is 30.8 dp high -- the measured row name box is 30 high inside a 34.3 dp
 * block -- and as wide as the row."
 */
export const BAR_PLACEHOLDER_HIGH: number = 30.8;

/** The title page: a 52 bar, 16:9 art, a 10 body margin. `title/Title.kt:138,199,209`. */
export const TITLE_BAR: number = P_TITLE_BAR_HEIGHT;
export const TITLE_ART_RATIO: number = 16 / 9;
export const TITLE_BODY_EDGE: number = P_TITLE_EDGE;

/** The title page's name, or its logo at 70 percent wide within 80. `title/Title.kt:263-264`. */
export const TITLE_NAME_TYPE: number = P_TITLE_NAME_SIZE;
export const TITLE_NAME_LINE: number = P_TITLE_NAME_LINE;
export const TITLE_LOGO_SHARE: number = 0.7;
export const TITLE_LOGO_HIGH: number = 80;

/** The title page's facts line, and its age badge. `title/Title.kt:243,249,258,264`. */
export const TITLE_FACTS_GAP: number = 8;
export const TITLE_FACTS_TYPE: number = 14;
export const TITLE_AGE_PAD_SIDE: number = 6;
export const TITLE_AGE_PAD_TOP: number = 2;
export const TITLE_AGE_TYPE: number = 12;

/** The title page's play button, synopsis, genres and three actions. `title/Title.kt:327,358,375-376,399-400,440-441,459-460,486-488`. */
export const TITLE_PLAY_HIGH: number = 48;
export const TITLE_PLAY_TYPE: number = 16;
export const TITLE_PLAY_ICON: number = 22;
export const TITLE_SYNOPSIS_TYPE: number = 16;
export const TITLE_SYNOPSIS_LINE: number = 21;
export const TITLE_SYNOPSIS_LINES: number = 3;
export const TITLE_ACTION_WIDE: number = 96;
export const TITLE_ACTION_GAP: number = 8;
export const TITLE_ACTION_ICON: number = 24;
export const TITLE_ACTION_WORD_GAP: number = 6;
export const TITLE_ACTION_TYPE: number = 12;

/** The title page's tabs: 48 boxes, a 4 accent line, words 15 bold. */
export const TITLE_TAB_HIGH: number = P_TITLE_TAB_HEIGHT;
export const TITLE_TAB_PAD: number = P_TITLE_TAB_PAD_X;
export const TITLE_TAB_LINE: number = P_TITLE_TAB_BAR_HEIGHT;
export const TITLE_TAB_TYPE: number = P_TITLE_TAB_TEXT_SIZE;

/** The profile gate's tiles: 72 avatars, and names 14.8 under them, 3.4 of it the line's own. `profiles/GateGrid.kt:51,191,201`. */
export const FACE_BOX: number = 72;
export const FACE_NAME_GAP: number = 11.4;
export const FACE_LETTER_TYPE: number = 32;
/** A gate face's corner. `profiles/GateGrid.kt:73`. */
export const FACE_CORNER: number = 10.8;
/** Between the gate's columns, and from one row's faces to the next's. `profiles/GateGrid.kt:93,94`. */
export const GATE_ROW_PITCH: number = 121.3;
export const GATE_COLUMN_GAP: number = 40;
/** The gate's grid is three across. `profiles/GateGrid.kt:97`. */
export const GATE_ACROSS: number = 3;

/**
 * Where the gate's first row of faces sits, and the arc sheet under it. `profiles/Gate.kt:336-340`,
 * which has them off the reference: the default top is 669.7, held to at least 340 and to the
 * screen less the system's bar and 241.4, which two rows and their names take. The sheet's apex is
 * 15.9 below it, the title block's bottom is 65.2 above it, and the art fills down to it.
 */
export const GATE_ROW_TOP: number = 669.7;
export const GATE_ROW_TOP_LEAST: number = 340;
export const GATE_ROW_TOP_ROOM: number = 241.4;
export const GATE_SHEET_DROP: number = 15.9;
export const GATE_BLOCK_LIFT: number = 65.2;
/** The arc of the sheet. `profiles/Gate.kt:375`. */
export const GATE_SHEET_RADIUS: number = 1465;
/** The gate's "who is watching" line, 29.2 above the first row, at 14. `profiles/Gate.kt:386,391-392`. */
export const GATE_LABEL_LIFT: number = 29.2;
export const GATE_LABEL_TYPE: number = 14;
export const GATE_LABEL_EDGE: number = 24;

/** The gate's carousel: a still every 3850 ms, zooming to 1.08 across it. `profiles/Gate.kt:68-69`. */
export const GATE_EVERY_MS: number = 3850;
export const GATE_ZOOM: number = 1.08;
/** Stills the carousel runs through. `profiles/Gate.kt:114`. */
export const GATE_STILLS: number = 3;
/** The crossfade between two of them. `profiles/Gate.kt:357`. */
export const GATE_FADE_MS: number = 350;
/** Profiles a server allows when its answer does not say. `profiles/Gate.kt:67`. */
export const PROFILES_MAX: number = 5;

/** The chips slide away in 220 ms and the page's tint follows in 600. `browse/Home.kt:130,129`. */
export const CHIPS_MS: number = 220;
export const TINT_MS: number = 600;
/** Past this much scroll the header stops being clear. `browse/Home.kt:133`. */
export const AT_TOP_WITHIN: number = 24;

/** The full page grid a row's name opens: three across, 8 down from its bar. `browse/Rows.kt:557,559`. */
export const GRID_ACROSS: number = 3;
export const GRID_EDGE_HIGH: number = 8;
/** That grid's own bar, and its title at 20 bold. `browse/Rows.kt:520,544-545`. */
export const GRID_BAR: number = 52;
export const GRID_TITLE_TYPE: number = 20;

/** Tiles past which a row offers the whole of itself as a page. `browse/Rows.kt:122`. */
export const ROW_OPENS_PAST: number = 10;

/** A tile's badges. `browse/Rows.kt:456-458,467-471`. */
export const BADGE_EDGE: number = 6;
export const BADGE_TYPE: number = 12;
export const BADGE_NEW_TYPE: number = 10;
export const BADGE_PAD_SIDE: number = 6;
export const BADGE_PAD_TOP: number = 2;
export const BADGE_NEW_PAD_SIDE: number = 5;

/** The progress bar under a tile. `browse/Rows.kt:352,358`. */
export const PROGRESS_HIGH: number = 3;

/** A Top 10 numeral: 92 high, 48 or 68 wide, drawn at 90 with a 3 stroke. `browse/Rows.kt:258-261,277,280,290`. */
export const RANK_NUMERAL_HIGH: number = 92;
export const RANK_NUMERAL_WIDE: number = 48;
export const RANK_NUMERAL_WIDE_TWO: number = 68;
export const RANK_NUMERAL_TYPE: number = 90;
export const RANK_STROKE: number = 3;
/** How much wider a ranked item is than the tile inside it. `browse/Rows.kt:258-259`. */
export const RANK_EXTRA: number = 26;
export const RANK_EXTRA_TWO: number = 34;

/**
 * How long search waits after a keystroke before asking. `apps/android/surfaces/tv/src/main/kotlin/
 * streams/tv/search/Search.kt:31`, which is the only surface in this project that has a search
 * screen -- the phone surface routes `/search` to the server and draws the answer as a page. So the
 * settle is measured, and the LAYOUT of a touch search screen is not: see the note in `Search.ets`.
 */
export const SETTLE_MS: number = 350;
/** Titles the television's search offers before anything is typed. `tv/search/Search.kt:32`. */
export const OFFERED: number = 12;

/** The More Like This tab: three across, 8 apart, 12 in on compact screens (`app/Sizes.kt:26-30`), 12 down (`title/MoreLike.kt:38-52`). */
export const MORE_ACROSS: number = 3;
export const MORE_GAP: number = 8;
export const MORE_EDGE_SIDE: number = 12;
export const MORE_EDGE_HIGH: number = 12;
/** A More Like This tile keeps the row tile's ratio and takes whatever width three columns leave. */
export const TILE_RATIO: number = TILE_WIDE / TILE_HIGH;

/** The Episodes tab: 10 in, a 36 season chip, 16 between episodes. `title/Episodes.kt:98,103,109,111,138`. */
export const EPISODES_EDGE: number = 10;
export const SEASON_CHIP_HIGH: number = 36;
export const SEASON_CHIP_PAD: number = 14;
export const SEASON_CHIP_GAP: number = 6;
export const SEASON_CHIP_TYPE: number = P_SEASON_CHIP_TEXT_SIZE;
export const EPISODE_GAP: number = 16;

/** One episode: a 130 x 80 still, 12 to its words. `title/Episodes.kt:234,238`. */
export const EPISODE_ART_WIDE: number = 130;
export const EPISODE_ART_HIGH: number = 80;
export const EPISODE_ROW_GAP: number = 12;
/** Its play ring, 36 across with a 1.5 edge and a 16 glyph. `title/Episodes.kt:249-258`. */
export const EPISODE_RING: number = 36;
export const EPISODE_RING_EDGE: number = 1.5;
export const EPISODE_RING_ICON: number = 16;
/** Its name, its length and its description. `title/Episodes.kt:286-288,296-298,306-310`. */
export const EPISODE_NAME_TYPE: number = P_EPISODE_TITLE_SIZE;
export const EPISODE_NAME_LINE: number = 20;
export const EPISODE_LENGTH_TYPE: number = P_EPISODE_LENGTH_SIZE;
export const EPISODE_TEXT_TYPE: number = P_EPISODE_OVERVIEW_SIZE;
export const EPISODE_TEXT_LINE: number = P_EPISODE_OVERVIEW_LINE;
export const EPISODE_TEXT_LINES: number = 4;

/** The season sheet: a 248 x 52 row per season, 22 chosen and 18 not. `title/Episodes.kt:172-184`. */
export const SEASON_ROW_WIDE: number = 248;
export const SEASON_ROW_HIGH: number = 52;
export const SEASON_TYPE_CHOSEN: number = 22;
export const SEASON_TYPE_IDLE: number = 18;
export const SEASON_SHEET_TOP: number = 90;
export const SEASON_SHEET_BOTTOM: number = 110;
export const SEASON_CLOSE: number = 64;

/** The gate's logo box and its name when it has none. `profiles/GateArt.kt:168-178`. */
export const GATE_LOGO_WIDE: number = 167.4;
export const GATE_LOGO_HIGH: number = 72.2;
export const GATE_NAME_WIDE: number = 220;
export const GATE_NAME_TYPE: number = 20;
/** Its line, 8.2 under the logo. `profiles/GateArt.kt:185-189`. */
export const GATE_LINE_TYPE: number = 14;
export const GATE_LINE_GAP: number = 8.2;

// ---------------------------------------------------------------------------------------------
// Added 2026-11-13. Every one of these was a bare number written at its call site until that day,
// which is 86 lengths across nine files and exactly the thing this file's head forbids: a number
// with no citation is a number this surface may not draw with, and `surfaces/touch/README.md`
// claimed none existed. `platform/tools/touch_check.py` now reads every length a screen draws with
// and fails on any that is not one of the names here, so the claim is held rather than made.
//
// They are grouped by what they belong to, not by the file they were found in.

/**
 * The thinnest line this surface draws: the billboard's second button, the floating bar's edge, a
 * chip's outline and the title page's rule under its facts. One device unit, not a figure off a
 * capture -- `browse/Header.kt:197`, `title/Title.kt:608` and the two borders write `1.dp`.
 */
export const HAIRLINE: number = 1;

/** The gap between a wide button's icon and its word. `browse/Billboard.kt`. */
export const WIDE_BUTTON_WORD_GAP: number = P_BILLBOARD_BUTTON_ICON_GAP;

/** The count drawn on the bell: 10 bold, min 18, 4 by 1 inside, 6 down and 8 in. `browse/Header.kt:117-124`. */
export const BELL_COUNT_MIN: number = P_TOP_BAR_BADGE_MIN;
export const BELL_COUNT_TYPE: number = 10;
export const BELL_COUNT_PAD_SIDE: number = 4;
export const BELL_COUNT_PAD_TOP: number = 1;
export const BELL_COUNT_TOP: number = 6;
export const BELL_COUNT_END: number = 8;

/** Personal page (`nav.mine`) header avatar and spacing. */
export const MINE_AVATAR_SIZE: number = P_MINE_AVATAR_SIZE;
export const MINE_AVATAR_CORNER: number = P_MINE_AVATAR_CORNER;
export const MINE_HEADER_EDGE: number = P_MINE_HEADER_EDGE;
export const MINE_HEADER_GAP: number = P_MINE_HEADER_GAP;
export const MINE_CARET_SIZE: number = P_MINE_CARET_SIZE;
export const MINE_CARET_GAP: number = P_MINE_CARET_GAP;

/** Search bar, suggestion chips, heading, and pre-query rows (`PhoneTokens`). */
export const SEARCH_ICON: number = P_SEARCH_ICON_SIZE;
export const SEARCH_ICON_GAP: number = P_SEARCH_ICON_GAP;
export const SEARCH_FIELD_TYPE: number = P_SEARCH_FIELD_SIZE;
export const SEARCH_HEADING_HIGH: number = P_SEARCH_HEADING_HEIGHT;
export const SEARCH_HEADING_TOP: number = P_SEARCH_HEADING_TOP;
export const SEARCH_HEADING_BOTTOM: number = P_SEARCH_HEADING_BOTTOM;
export const SEARCH_ROW_HIGH: number = P_SEARCH_ROW_HEIGHT;
export const SEARCH_ROW_GAP: number = P_SEARCH_ROW_GAP;
export const SEARCH_THUMB_WIDE: number = P_SEARCH_THUMB_WIDTH;
export const SEARCH_THUMB_GAP: number = P_SEARCH_THUMB_GAP;
export const SEARCH_TITLE_TYPE: number = P_SEARCH_TITLE_SIZE;
export const SEARCH_PLAY_RING: number = P_SEARCH_PLAY_RING;
export const SEARCH_PLAY_ICON: number = P_SEARCH_PLAY_ICON;
export const SEARCH_PLAY_STROKE: number = P_SEARCH_PLAY_STROKE;
export const SEARCH_CHIP_HIGH: number = P_SEARCH_CHIP_HEIGHT;
export const SEARCH_CHIP_GAP: number = P_SEARCH_CHIP_GAP;
export const SEARCH_CHIP_PAD: number = P_SEARCH_CHIP_PAD_X;
export const SEARCH_CHIP_TYPE: number = P_SEARCH_CHIP_TEXT_SIZE;

/** After the last box of the top bar, so the row ends on a gap and not on the edge. `browse/Header.kt:130`. */
export const BAR_BOX_GAP: number = 4;

/** A chip that drops: the gap before its caret, and the caret. `browse/Header.kt:213-214`. */
export const CHIP_CARET_GAP: number = 4;
export const CHIP_CARET: number = 18;

/**
 * The kids badge on a face: 8 bold in a pill with a white edge, 4 by 1.5 inside, and inset 4.7
 * from the corner it sits in. `profiles/GateGrid.kt:209-217`.
 */
export const KIDS_BADGE_TYPE: number = 8;
export const KIDS_BADGE_EDGE: number = 0.75;
export const KIDS_BADGE_PAD_SIDE: number = 4;
export const KIDS_BADGE_PAD_TOP: number = 1.5;
export const BADGE_INSET: number = 4.7;
/** The same badge beside a name, which is square: a third of a chip's corner. `mine/Mine.kt:287`. */
export const KIDS_BADGE_CORNER: number = 2;

/** The pencil over a face in manage mode. `profiles/GateGrid.kt:236`. */
export const GATE_PENCIL: number = 26;

/**
 * A face's name, and the padlock under it when the profile has a PIN: 12, two under the name.
 * `profiles/GateGrid.kt:248,258-263,307`.
 *
 * CORRECTED 2026-11-13. This surface drew the name at 13 and the padlock at 16 laid over the
 * face's bottom corner. The Kotlin draws the name at 14 and the padlock at 14 BELOW the name, and
 * neither number nor place was a decision recorded anywhere here -- they were a transcription. The
 * citation check could not see it, because the sizes were not in this file at all.
 */
export const FACE_NAME_TYPE: number = 14;
export const FACE_LOCK: number = 12;
export const FACE_LOCK_GAP: number = 2;

/** Between the billboard and the first row. `browse/Home.kt:232`. */
export const BILLBOARD_GAP: number = 16;

/** The list of genres: its plate, where it hangs on a page and on Home, and its lines. `browse/Genres.kt`. */
export const GENRES_WIDE: number = P_GENRES_WIDTH;
export const GENRES_EDGE: number = P_GENRES_EDGE;
export const GENRES_EDGE_HOME: number = P_GENRES_EDGE_HOME;
export const GENRES_LINE: number = P_GENRES_LINE;
export const GENRES_PAD: number = P_GENRES_PAD;
export const GENRES_TYPE: number = P_GENRES_TEXT_SIZE;
/** The air above and below that plate, and inside it. `browse/Genres.kt:81,85`. */
export const GENRES_AIR: number = 6;
/** The box round the pencil of the profile sheet. `mine/Mine.kt:583`. */
export const CLOSE_BOX: number = 56;

/** The gap between the back arrow and the name on a page a row's name opens. `browse/Rows.kt:540`. */
export const GRID_BAR_GAP: number = 8;

/** The New badge's corner. `browse/Rows.kt:470`. */
export const BADGE_NEW_CORNER: number = 4;

/** A Continue tile's two round buttons: the glyph inside, and the room beside its word. `browse/Rows.kt:369,385,400`. */
export const CONTINUE_ICON: number = 20;
export const CONTINUE_WORD_PAD: number = 4;

/** The title page's facts line, 8 under the name. `title/Title.kt:239`. */
export const TITLE_FACTS_TOP: number = 8;

/** A title that has not arrived: its line at 15, 10 down, and the reminder 8 under that. `title/Title.kt:308-310,324`. */
export const TITLE_COMING_TYPE: number = 15;
export const TITLE_COMING_TOP: number = 10;
export const TITLE_REMIND_TOP: number = 8;

/** Between a wide title-page button's icon and its word. `title/Title.kt:339`. */
export const TITLE_BUTTON_WORD_GAP: number = 8;

/** The play button, 10 under the facts; the synopsis 12 under that. */
export const TITLE_PLAY_TOP: number = P_TITLE_BUTTON_TOP;
export const TITLE_SYNOPSIS_TOP: number = P_TITLE_SYNOPSIS_TOP;

/** The row of actions: 16 down, 4 in, each 4 deep inside. `title/Title.kt:457,497`. */
export const TITLE_ACTIONS_TOP: number = 16;
export const TITLE_ACTIONS_START: number = 4;
export const TITLE_ACTION_PAD_HIGH: number = 4;

/** The three ratings: 4 apart, 8 under the actions, 8 by 4 inside. `title/Title.kt:481,497,513`. */
export const RATE_GAP: number = 4;
export const RATE_TOP: number = 8;
export const RATE_PAD_SIDE: number = 8;
export const RATE_PAD_HIGH: number = 4;

/** The season chip, 12 clear above and below. `title/Episodes.kt:96,126`. */
export const SEASON_CHIP_TOP: number = 12;

/** One episode: its length 2 under its name, its description 8 under that, 4 deep in all. `title/Episodes.kt:223,291,306`. */
export const EPISODE_LENGTH_TOP: number = 2;
export const EPISODE_TEXT_TOP: number = P_EPISODE_OVERVIEW_TOP;
export const EPISODE_PAD_HIGH: number = 4;

/** The season sheet's close, off the foot. `title/Episodes.kt:188`. */
export const SEASON_CLOSE_LIFT: number = 20;

// ---------------------------------------------------------------------------------------------
// NOT MEASURED. Two numbers this surface chose, and the only two in this file.
//
// Each one is a substitution rather than a port: the Android surface draws its close as two lines
// on a `Canvas` (`title/Title.kt:179-180`, `title/Episodes.kt:198-199`), and
// this surface draws the multiplication sign at a size that fills the same box, because ArkUI's
// canvas text was already the one `ASSUMED` call in `Tiles.ets` and a glyph needs none of it. The
// Kotlin's own numbers are the canvas box -- 20 and 16 -- and a type size is not a box size,
// so citing them here would be a false citation.
//
// `platform/tools/touch_check.py` holds this list exactly: a third number cannot join it quietly,
// and taking one away without giving it a citation fails too. What would settle both is one
// look at the drawn screen, which wants the SDK.

/** The title page's close glyph, in a 48 box. `title/Title.kt:179` draws a 16 canvas instead. */
export const TITLE_CLOSE_GLYPH_TYPE: number = 20;
/** The season sheet's close glyph, in a 64 box. `title/Episodes.kt:189,196` draws a 20 canvas instead. */
export const SEASON_CLOSE_GLYPH_TYPE: number = 30;

/** The rule under the title page's actions, 16 down from them. `title/Title.kt:606`. */
export const TITLE_RULE_TOP: number = 16;

// ---------------------------------------------------------------------------------------------
// The notices, from `notifications/Notifications.kt:75-226`.

/** The lines: 4 over the first, no wider than 720. `notifications/Notifications.kt:137-139`. */
export const FEED_TOP: number = 4;
export const FEED_WIDE: number = 720;

/** One notice: 88 high at least, 11 above and below, a dot of 7 in 19 by 62. `notifications/Notifications.kt:193-196`. */
export const FEED_LINE_HIGH: number = 88;
export const FEED_PAD_HIGH: number = 11;
export const FEED_DOT_BOX: number = 19;
export const FEED_DOT: number = 7;

/** Its picture, 110 by 62, then its words 16 on, 12 from the edge and 4 apart. `notifications/Notifications.kt:200-208`. */
export const FEED_ART_WIDE: number = 110;
export const FEED_ART_HIGH: number = 62;
export const FEED_WORDS_START: number = 16;
export const FEED_WORDS_END: number = 12;
export const FEED_WORDS_GAP: number = 4;
export const FEED_TYPE: number = 16;
export const FEED_DAY_TYPE: number = 14;

/** The plates before the lines arrive: 140 by 79 and 130 by 16, from 12 in and 10 down. `notifications/Notifications.kt:217-222`. */
export const FEED_WAIT_START: number = 12;
export const FEED_WAIT_TOP: number = 10;
export const FEED_WAIT_GAP: number = 8.5;
export const FEED_WAIT_BESIDE: number = 9;
export const FEED_WAIT_WIDE: number = 140;
export const FEED_WAIT_HIGH: number = 79;
export const FEED_WAIT_NAME_WIDE: number = 130;
export const FEED_WAIT_NAME_HIGH: number = 16;

/**
 * The lines Settings and the profile pages still draw with, and the 22 that stands over them.
 * `settings/Settings.kt:304-420`, `parts/Page.kt:292`.
 */
export const NOTICE_BAR_EDGE: number = 4;
export const NOTICE_TITLE_TYPE: number = 22;
export const NOTICE_LIST_PAD: number = 8;
export const NOTICE_PAD_SIDE: number = 16;
export const NOTICE_PAD_HIGH: number = 10;
export const NOTICE_NAME_TYPE: number = 16;
export const NOTICE_DATE_GAP: number = 4;
export const NOTICE_DATE_TYPE: number = 13;

// ---------------------------------------------------------------------------------------------
// The player screen, read from `apps/android/surfaces/phone/src/main/kotlin/streams/phone/watch/Watch.kt`.

/** The controls stay up for 3000 ms, 24 in from the edge, the clock 14 above a 4 bar. `watch/Watch.kt:93,399,403,405,437`. */
export const WATCH_CONTROLS_MS: number = 3000;
export const WATCH_PAD: number = 24;
export const WATCH_CLOCK_BOTTOM: number = 14;
export const WATCH_CLOCK_TYPE: number = 14;
export const WATCH_BAR_HIGH: number = 4;

/** The player top bar: 16 by 12 padding, 12 between back and title (16) / episode (13). `watch/Watch.kt:291,293,315,325`. */
export const WATCH_BAR_PAD_SIDE: number = 16;
export const WATCH_BAR_PAD_HIGH: number = 12;
export const WATCH_BAR_GAP: number = 12;
export const WATCH_TITLE_TYPE: number = 16;
export const WATCH_EPISODE_TYPE: number = 13;

/** Center transport: 36 apart, 56 seek circles with 32 icons, 68 play/pause circle with 36 icon. `watch/Watch.kt:336,341,351,357,370`. */
export const WATCH_TRANSPORT_GAP: number = 36;
export const WATCH_SEEK_BOX: number = 56;
export const WATCH_SEEK_ICON: number = 32;
export const WATCH_PLAY_BOX: number = 68;
export const WATCH_PLAY_ICON: number = 36;

/** Bottom actions and pills: 8 top, 16 apart, 12 by 8 button padding, 8 icon gap, 20 icon. `watch/Watch.kt:458-459,471,473,478,523,532,540,560,569`. */
export const WATCH_ACTIONS_TOP: number = 8;
export const WATCH_ACTIONS_GAP: number = 16;
export const WATCH_ACTION_PAD_SIDE: number = 12;
export const WATCH_ACTION_PAD_HIGH: number = 8;
export const WATCH_ACTION_ICON_GAP: number = 8;
export const WATCH_ACTION_ICON: number = 20;
export const WATCH_SKIP_SHOWN_BOTTOM: number = 168;
export const WATCH_PILL_PAD_SIDE: number = 16;
export const WATCH_PILL_PAD_HIGH: number = 10;
export const WATCH_SMALL_ICON: number = 18;
export const WATCH_UNLOCK_BOTTOM: number = 28;
export const WATCH_UNLOCK_PAD_SIDE: number = 18;

/** Track picker sheet: at most 720 wide and 460 tall, 20 vertical pad, 15 option type, 10 by 12 row pad. `watch/Watch.kt:626-627,636,653,736,743`. */
export const WATCH_SHEET_WIDE: number = 720;
export const WATCH_SHEET_HIGH: number = 460;
export const WATCH_SHEET_PAD_HIGH: number = 20;
export const WATCH_OPTION_TYPE: number = 15;
export const WATCH_OPTION_PAD_SIDE: number = 10;
export const WATCH_OPTION_PAD_HIGH: number = 12;

// ---------------------------------------------------------------------------------------------
// The parts the pages before and beside the films are made of, from `parts/Page.kt:79-300`,
// `parts/Lines.kt:43-105` and `parts/Typed.kt:79-162`.


/** A page of lines or of typing: no wider than 640, 24 clear at its foot. `parts/Page.kt:173`. */
export const STEP_WIDE: number = 640;
export const STEP_FOOT: number = 24;

/** A white button as wide as its words, 44 high. `parts/Page.kt:212-215`. */
export const LIGHT_HIGH: number = 44;
export const LIGHT_SIDE: number = 24;
export const PRESS_TYPE: number = 16;

/** The buttons as wide as the page: 48 high, 16 beside their words, a ring of 20 while they work. `parts/Page.kt:224-253`. */
export const PRESS_HIGH: number = 48;
export const PRESS_SIDE: number = 16;
export const PRESS_AIR: number = 10;
export const PRESS_WAIT: number = 20;

/** Words that are pressed: 15, reached in 44. `parts/Page.kt:262-265`. */
export const WORD_HIGH: number = 44;
export const WORD_TYPE: number = 15;

/** A cross in a disc, reached in 44, drawn 1.8 wide. `parts/Page.kt:272-275`. */
export const CROSS_BOX: number = 44;
export const CROSS_LINE: number = 1.8;

/** A page that has only a reason on it: 480 at most, 32 beside, 12 apart. `parts/Page.kt:287-294`. */
export const REASON_WIDE: number = 480;
export const REASON_SIDE: number = 32;
export const REASON_GAP: number = 12;
export const REASON_ART_GAP: number = 6;
export const REASON_ACTION_TOP: number = 8;
export const REASON_TYPE: number = 22;
export const REASON_HELP_TYPE: number = 16;

/** What is kept clear over and under it when it is taller than the screen. `help/Problem.kt:33`. */
export const PROBLEM_AIR: number = 32;

/** Why something typed was not taken. `parts/Page.kt:302`. */
export const WRONG_TYPE: number = 14;

/** The name of a group of lines. `parts/Lines.kt:43`. */
export const GROUP_SIDE: number = 16;
export const GROUP_TOP: number = 20;
export const GROUP_FOOT: number = 4;
export const GROUP_TYPE: number = 16;

/** A line that opens something, edge to edge and in a card of its own. `parts/Lines.kt:55-75`. */
export const OPEN_HIGH: number = 59.7;
export const OPEN_CARD_HIGH: number = 64;
export const OPEN_SIDE: number = 16;
export const OPEN_CARD_SIDE: number = 14;
export const OPEN_AIR: number = 12;
export const OPEN_MARK: number = 24;
export const OPEN_MARK_GAP: number = 16;
export const OPEN_CARD_MARK_GAP: number = 12;
export const OPEN_GAP: number = 5;
export const OPEN_TYPE: number = 16;
export const OPEN_HELP_TYPE: number = 13;
export const OPEN_HELP_GAP: number = 3;
export const OPEN_ON_GAP: number = 12;

/** The marks drawn at the start of a line: a page 15 by 19, a mast 22 by 20, both 1.7 wide. `parts/Lines.kt:66-67`. */
export const MARK_PAGE_WIDE: number = 15;
export const MARK_PAGE_HIGH: number = 19;
export const MARK_MAST_WIDE: number = 22;
export const MARK_MAST_HIGH: number = 20;
export const MARK_LINE: number = 1.7;

/** A line to type in: 56 high, 16 beside its words, its name rising 13 and its text sinking 7. `parts/Typed.kt:83-125`. */
export const TYPED_HIGH: number = 56;
export const TYPED_SIDE: number = 16;
export const TYPED_RISE: number = 13;
export const TYPED_SINK: number = 7;
export const TYPED_TYPE: number = 16;
export const TYPED_SMALLER: number = 4;
export const TYPED_EDGE: number = 1;
export const TYPED_EDGE_HERE: number = 2;
export const TYPED_LIFT_MS: number = 150;

/** The way to see a password: an eye of 24 in 52. `parts/Typed.kt:143,152`. */
export const EYE_BOX: number = 52;
export const EYE: number = 24;

/** The bell of an empty page. `parts/BellArt.kt:42`. */
export const BELL_ART: number = 112;

// ---------------------------------------------------------------------------------------------
// The first page, sign-in and the television's code, from `door/Doors.kt:102-545`.

/** How long each title stands behind the first page, and how long one takes to become the next. `door/Doors.kt:102-103`. */
export const FIRST_STANDS_MS: number = 4400;
export const FIRST_TURNS_MS: number = 500;

/** The first page's bar: its mark in 38, 16 from the edges and 6 down. `door/Doors.kt:164-169`. */
export const FIRST_MARK: number = 38;
export const FIRST_BAR_SIDE: number = 16;
export const FIRST_BAR_TOP: number = 6;
export const FIRST_HELP_SIDE: number = 8;

/** Its foot: 420 at most, 20 beside, 16 under; the large mark 48 above the words. `door/Doors.kt:173-179`. */
export const FIRST_WIDE: number = 420;
export const FIRST_SIDE: number = 20;
export const FIRST_FOOT: number = 16;
export const FIRST_LARGE_MARK: number = 96;
export const FIRST_MARK_GAP: number = 48;

/** The dots under a title's name. `door/Doors.kt:183-187`. */
export const FIRST_DOTS_TOP: number = 18;
export const FIRST_DOTS_FOOT: number = 26;
export const FIRST_DOT: number = 6;

/** Its line and its two buttons, 52 high and 10 apart. `door/Doors.kt:191-194`. */
export const FIRST_LEAD_TYPE: number = 17;
export const FIRST_LEAD_FOOT: number = 20;
export const FIRST_PRESS_GAP: number = 10;
export const FIRST_PRESS_HIGH: number = 52;
export const FIRST_PRESS_TYPE: number = 17;

/** A title over its picture: its lettering in 240 by 84, or its name at 30. `door/Doors.kt:216-222`. */
export const FIRST_TITLE_GAP: number = 10;
export const FIRST_TRENDING_TYPE: number = 14;
export const FIRST_LOGO_WIDE: number = 240;
export const FIRST_LOGO_HIGH: number = 84;
export const FIRST_NAME_TYPE: number = 30;

/** Sign-in's bar: 4 beside, its mark in 32. `door/Doors.kt:355-360`. */
export const SIGN_BAR_SIDE: number = 4;
export const SIGN_HELP_SIDE: number = 12;
export const SIGN_MARK: number = 32;

/** Its page: 28 down, 32 under, 16 between its parts. `door/Doors.kt:367-422`. */
export const SIGN_TOP: number = 28;
export const SIGN_FOOT: number = 32;
export const SIGN_GAP: number = 16;
export const SIGN_TITLE_TYPE: number = 30;
export const SIGN_LEAD_TYPE: number = 16;
export const SIGN_LEAD_GAP: number = 3;
export const SIGN_GOOD_TYPE: number = 15;
export const SIGN_GOOD_PAD: number = 14;
export const SIGN_HINT_TYPE: number = 13;
export const SIGN_FINISH_TOP: number = 4;

/** The other ways in, 8 apart under the main one. `door/Doors.kt:425-474`. */
export const SIGN_WAYS_GAP: number = 8;
export const SIGN_OR_TYPE: number = 14;
export const SIGN_OR_AIR: number = 4;
export const SIGN_BESIDE_GAP: number = 6;
export const SIGN_ASK_TYPE: number = 15;

/** Letting a television in: 36 down, 20 apart. `door/Doors.kt:518-520,532`. */
export const PAIR_TOP: number = 36;
export const PAIR_GAP: number = 20;
export const PAIR_DONE_TYPE: number = 22;

/** The television drawn over it, 132 by 78 with a line of 3 round it, its foot 46 wide 7 below. `door/Doors.kt:524-529`. */
export const PAIR_WIDE: number = 132;
export const PAIR_HIGH: number = 78;
export const PAIR_EDGE_WIDE: number = 135;
export const PAIR_EDGE_HIGH: number = 81;
export const PAIR_EDGE: number = 3;
export const PAIR_CORNER: number = 11.5;
export const PAIR_CHECK: number = 40;
export const PAIR_MARK: number = 30;
export const PAIR_STAND_TOP: number = 7;
export const PAIR_STAND_WIDE: number = 46;

// ---------------------------------------------------------------------------------------------
// The help, from `help/Help.kt:113-190`, `help/Reading.kt:89-170` and `help/Network.kt:79-128`.

/** What stands over its lines: 10 down and 11 under. `help/Help.kt:115-117`. */
export const HELP_SIDE: number = 16;
export const HELP_INTRO_TOP: number = 10;
export const HELP_INTRO_FOOT: number = 11;
export const HELP_INTRO_TYPE: number = 15;
export const HELP_LINE_GAP: number = 1;
export const HELP_QUIET_TYPE: number = 16;

/** Its search: 48 high, 14 beside, a glass of 20 and a cross of 22. `help/Help.kt:173-189`. */
export const HELP_ASK_FOOT: number = 13;
export const HELP_ASK_HIGH: number = 48;
export const HELP_ASK_SIDE: number = 14;
export const HELP_ASK_GAP: number = 12;
export const HELP_ASK_ICON: number = 20;
export const HELP_ASK_TYPE: number = 16;
export const HELP_ASK_CROSS: number = 22;
/** How long after the last letter it asks. `help/Help.kt:96`. */
export const HELP_ASK_MS: number = 250;

/** An answer: 16 round it, its parts 20 apart. `help/Reading.kt:89-102`. */
export const READ_PAD: number = 16;
export const READ_GAP: number = 20;
export const READ_WAIT_HIGH: number = 160;
export const READ_WAIT: number = 24;
export const READ_REASON_AIR: number = 60;
export const READ_ALIKE_TOP: number = 12;
export const READ_ALIKE_FOOT: number = 7;
export const READ_ALIKE_GAP: number = 8;

/** One part of it, folded or not. `help/Reading.kt:114-127`. */
export const READ_PART_GAP: number = 12;
export const READ_FOLD_HIGH: number = 44;
export const READ_FOLD_MS: number = 200;
export const READ_NAME_TYPE: number = 18;
export const READ_CARET: number = 14;

/** Its paragraphs, steps and notes. `help/Reading.kt:139-168`. */
export const READ_STEP_GAP: number = 10;
export const READ_STEP_BESIDE: number = 12;
export const READ_NUMBER_WIDE: number = 18;
export const READ_TYPE: number = 16;
export const READ_NOTE_TYPE: number = 15;
export const READ_NOTE_PAD: number = 14;
export const READ_NOTE_GAP: number = 8;
export const READ_LINE_GAP: number = 5;

/** A look at the network: a mast 226 by 252, or 0.4 of the page where that is less. `help/Network.kt:87-104,124-128`. */
export const NET_WIDE: number = 226;
export const NET_HIGH: number = 252;
export const NET_SHARE: number = 0.4;
export const NET_LINE: number = 6;
export const NET_TOP: number = 24;
export const NET_FOOT: number = 40;
export const NET_NAME_TYPE: number = 20;
export const NET_TYPE: number = 16;
export const NET_SIDE: number = 24;
export const NET_WORDS_TOP: number = 14;
export const NET_WORDS_FOOT: number = 28;
export const NET_PULSE_MS: number = 700;

/** One page over another comes in within 250 and goes within 220. `parts/Page.kt:193`. */
export const STACK_IN_MS: number = 250;
export const STACK_OUT_MS: number = 220;

/** The title page's credits: names shown before the way to the rest, 13 type on 18 lines. `title/More.kt:143`. */
export const TITLE_GENRES_FEW: number = 3;
export const TITLE_GENRES_TOP: number = P_TITLE_CREDITS_TOP;
export const TITLE_CREDITS_TYPE: number = P_TITLE_CREDITS_SIZE;
export const TITLE_CREDITS_LINE: number = P_TITLE_CREDITS_LINE;
export const TITLE_MADE_BY_TOP: number = P_TITLE_MADE_BY_TOP;

/** The rest of a title's facts: a 56 bar, rows 39 apart, 20 headings, 17 names, a 28 cross. `title/More.kt:57,61,70,77,93,101,111,116,134`. */
export const MORE_SHEET_BAR: number = 56;
export const MORE_SHEET_EDGE: number = 24;
export const MORE_CLOSE: number = 28;
export const MORE_CLOSE_EDGE: number = 10;
export const MORE_CLOSE_GLYPH: number = 20;
export const MORE_ROW: number = 39;
export const MORE_HEAD_TOP: number = 18;
export const MORE_HEAD_GAP: number = 9;
export const MORE_HEAD_TYPE: number = 20;
export const MORE_NAME_TYPE: number = 17;
export const MORE_TICKET_TYPE: number = 15;

/** The age ticket, in shares of its label's type size, and its own crisp corner. `apps/android/surfaces/shared/src/main/kotlin/streams/shared/AgeTicket.kt:93,94,95,96,99`. */
export const TICKET_HIGH: number = 1.7;
export const TICKET_LEAST: number = 2.4;
export const TICKET_BESIDE: number = 0.85;
export const TICKET_NOTCH: number = 0.28;
export const TICKET_CORNER: number = 2;

/** A face's corner is the card's on a 56 face and the same share of it on a smaller one; the chosen
 * one wears a 1.5 line. `parts/BottomBar.kt:196,205`. */
export const FACE_WHOLE: number = 56;
export const FACE_RING: number = 1.5;

// ---------------------------------------------------------------------------------------------
// Profile sheet (`161809`), Edit Profile (`161811`), and App Settings (`161811` row cards).

/** Profile sheet drag handle, header, hero card, other profiles, Manage pill, and 4 action rows.
 * `mine/Mine.kt:482-732,960-990`. */
export const SHEET_HANDLE_WIDE: number = 32;
export const SHEET_HANDLE_HIGH: number = 4;
export const SHEET_HANDLE_TOP: number = 10;
export const SHEET_BAR_HIGH: number = 56;
export const SHEET_BAR_EDGE: number = 10;
export const SHEET_CLOSE_INNER: number = 34;
export const SHEET_HERO_FACE: number = 100;
export const SHEET_HERO_GAP: number = 10;
export const SHEET_HERO_NAME_TYPE: number = 17;
export const SHEET_HERO_LETTER_TYPE: number = 40;
export const SHEET_OTHER_FACE: number = 64;
export const SHEET_OTHER_COLUMN: number = 72;
export const SHEET_OTHER_GAP: number = 6;
export const SHEET_OTHER_NAME_TYPE: number = 15;
export const SHEET_OTHERS_TOP: number = 24;
export const SHEET_MANAGE_HIGH: number = 43;
export const SHEET_MANAGE_PAD: number = 17;
export const SHEET_MANAGE_V_PAD: number = 28;
export const SHEET_ROW_HIGH: number = 58;
export const SHEET_ROW_PAD: number = 14;
export const SHEET_ROW_TYPE: number = 17;
export const SHEET_ROW_ICON_GAP: number = 14;
export const SHEET_CHEVRON: number = 20;

/** Edit Profile avatar badge, name field, and subtitle appearance sub-page.
 * `profiles/EditProfile.kt:280-360,1560-1695`. */
export const EDIT_AVATAR_BOX: number = 108;
export const EDIT_BADGE_BOX: number = 26;
export const EDIT_BADGE_CORNER: number = 6;
export const EDIT_BADGE_ICON: number = 16;
export const EDIT_NAME_MAX: number = 301;
export const EDIT_NAME_HIGH: number = 56;
export const EDIT_NAME_TYPE: number = 17;
export const SUBTITLE_PREVIEW_HIGH: number = 160;
export const SUBTITLE_CHIP_HIGH: number = 44;
export const SUBTITLE_SIZE_SMALL: number = 12;
export const SUBTITLE_SIZE_LARGE: number = 20;
export const SUBTITLE_TAB_LINE: number = 3;

/** App Settings top bar, section headings, rounded row cards, and network icon.
 * `settings/Settings.kt:250-560,620-725`. */
export const SETTINGS_BAR_HIGH: number = 56;
export const SETTINGS_TITLE_TYPE: number = 20;
export const SETTINGS_SECTION_TOP: number = 20;
export const SETTINGS_SECTION_GAP: number = 8;
export const SETTINGS_ROW_HIGH: number = 64;
export const SETTINGS_ROW_PAD_X: number = 14;
export const SETTINGS_ROW_PAD_Y: number = 12;
export const SETTINGS_SUB_GAP: number = 5;
export const NETWORK_ICON: number = 64;

// ---------------------------------------------------------------------------------------------
// The parts the pages of the personal tab share, and New & Popular.

/** The room after a page's name, and how far that name follows the viewer's text size. `parts/PageBar.kt:40-70`. */
export const PAGE_NAME_END: number = 8;
export const BAR_TYPE_GROWS: number = 1.15;

/** The cross that shuts a sheet: 12 wide on a disc of 32, its line 1.8. `parts/Sheet.kt:47-58`. */
export const CLOSE_DISC: number = 32;
export const CLOSE_CROSS: number = 12;
export const CLOSE_LINE: number = 1.8;

/** The picture at the start of a settings line, and the line it is drawn with. `parts/LineMarks.kt:15-24`. */
export const LINE_MARK: number = 24;
export const LINE_MARK_STROKE: number = 1.7;
/** The arrow at its end. `settings/Settings.kt:822-830`. */
export const LINE_ARROW: number = 24;

/** A switch, as wide and as high as the Android phone draws one, and its knob: Material's own, which `settings/Settings.kt:858-868` uses as it stands. */
export const SWITCH_WIDE: number = 52;
export const SWITCH_HIGH: number = 32;
export const SWITCH_KNOB: number = 24;

/** The pills of New & Popular: 36 high in a row of 52, 8.5 apart, a picture of 21 and words at 15. `browse/NewPopular.kt:109-110,316-361`. */
export const PILL_HIGH: number = 36;
export const PILL_ROW: number = 52;
export const PILL_GAP: number = 8.5;
export const PILL_ART: number = 21;
export const PILL_PAD: number = 12;
export const PILL_ART_GAP: number = 6;
export const PILL_TYPE: number = 15;

/** Its list: 8 under the pills, 17 between two lines, a card no wider than 640, a section's name at 22. `browse/NewPopular.kt:106-117,220,292-300`. */
export const NEW_LIST_TOP: number = 8;
export const NEW_GAP: number = 17;
export const NEW_WIDE: number = 640;
export const NEW_SECTION_TYPE: number = 22;
export const NEW_SECTION_TOP: number = 6;

/** Its cards: the age 8 in at 10.6, a logo within 200 by 58 or a name at 24 on 28, the day at 18, three lines of story. `browse/NewPopular.kt:106-117,369-459`. */
export const NEW_AGE_EDGE: number = 8;
export const NEW_AGE_TYPE: number = 10.6;
export const NEW_PAD: number = 12;
export const NEW_FOOT: number = 16;
export const NEW_LINE_GAP: number = 8;
export const NEW_LOGO_WIDE: number = 200;
export const NEW_LOGO_HIGH: number = 58;
export const NEW_NAME_TYPE: number = 24;
export const NEW_NAME_LINE: number = 28;
export const NEW_DAY_TYPE: number = 18;
export const NEW_STORY_TYPE: number = 16;
export const NEW_STORY_LINE: number = 24;
export const NEW_STORY_LINES: number = 3;

/** What can be done on a card: 48 high, 10 apart, 17 beside a picture of 22 and words at 16. `browse/NewPopular.kt:106-117,463-471,504-522`. */
export const NEW_PRESS_TOP: number = 6;
export const NEW_PRESS_GAP: number = 10;
export const NEW_PRESS_HIGH: number = 48;
export const NEW_PRESS_PAD: number = 17;
export const NEW_PRESS_ICON: number = 22;
export const NEW_PRESS_ICON_GAP: number = 8;
export const NEW_PRESS_TYPE: number = 16;
/** What stands under the picture of a card that has not come yet. `browse/NewPopular.kt:524-544`. */
export const NEW_WAIT_HIGH: number = 190;

// ---------------------------------------------------------------------------------------------
// Downloads page, personal tab Downloads card, Title SaveButton / SaveArrow, and offline pill.

/** Personal tab Downloads card tokens from `platform/tokens/phone.json` (`mine/Mine.kt:327-395`). */
export const DOWNLOADS_CARD_EDGE: number = P_DOWNLOADS_CARD_EDGE;
export const DOWNLOADS_CARD_PAD_X: number = P_DOWNLOADS_CARD_PAD_X;
export const DOWNLOADS_CARD_PAD_Y: number = P_DOWNLOADS_CARD_PAD_Y;
export const DOWNLOADS_CARD_GAP: number = P_DOWNLOADS_CARD_GAP;
export const DOWNLOADS_CARD_ICON: number = P_DOWNLOADS_CARD_ICON;
export const DOWNLOADS_CARD_ICON_GAP: number = P_DOWNLOADS_CARD_ICON_GAP;
export const DOWNLOADS_CARD_TITLE_TYPE: number = P_DOWNLOADS_CARD_TITLE_SIZE;
export const DOWNLOADS_CARD_HELP_TYPE: number = P_DOWNLOADS_CARD_HELP_SIZE;
export const DOWNLOADS_CARD_GAP_BELOW: number = P_DOWNLOADS_CARD_GAP_BELOW;

/** Downloads count badge and indented help text on personal tab. `mine/Mine.kt:360-395`. */
export const DOWNLOADS_CARD_HELP_INDENT: number = 34;
export const DOWNLOADS_CARD_COUNT_PAD_X: number = 8;
export const DOWNLOADS_CARD_COUNT_PAD_Y: number = 2;
export const DOWNLOADS_CARD_COUNT_TYPE: number = 12;
export const MINE_LIST_TOP: number = 10;

/** Downloads screen rows, thumbnails, play disc, checkbox, notices, empty state, and storage bar.
 * `downloads/Downloads.kt:120-430`. */
export const DOWNLOAD_ROW_GAP: number = 16;
export const DOWNLOAD_LIST_TOP: number = 8;
export const DOWNLOAD_ROW_MAX: number = 760;
export const DOWNLOAD_THUMB_WIDE: number = 130;
export const DOWNLOAD_THUMB_HIGH: number = 80;
export const DOWNLOAD_PLAY_DISC: number = 36;
export const DOWNLOAD_PLAY_ICON: number = 16;
export const DOWNLOAD_PLAY_EDGE: number = 1.5;
export const DOWNLOAD_TEXT_GAP: number = 3;
export const DOWNLOAD_TITLE_TYPE: number = 14;
export const DOWNLOAD_TITLE_LINE: number = 18;
export const DOWNLOAD_META_TYPE: number = 12;
export const DOWNLOAD_META_LINE: number = 15;
export const DOWNLOAD_PICK_BOX: number = 24;
export const DOWNLOAD_PICK_ICON: number = 14;
export const DOWNLOAD_DELETE_MAX: number = 480;
export const DOWNLOAD_EMPTY_CIRCLE: number = 120;
export const DOWNLOAD_EMPTY_ICON: number = 56;
export const DOWNLOAD_EMPTY_PAD: number = 32;
export const DOWNLOAD_EMPTY_GAP: number = 24;
export const DOWNLOAD_EMPTY_TITLE_TYPE: number = 20;
export const DOWNLOAD_EMPTY_HELP_LINE: number = 21;
export const DOWNLOAD_NOTICE_PAD_Y: number = 12;
export const DOWNLOAD_NOTICE_LINE: number = 19;
export const STORAGE_BAR_HIGH: number = 12;
export const STORAGE_BAR_CORNER: number = 4;
export const STORAGE_DOT: number = 8;
export const STORAGE_DOT_GAP: number = 4;
export const STORAGE_TEXT_TYPE: number = 13;
export const STORAGE_CARD_PAD_X: number = 16;
export const STORAGE_CARD_PAD_Y: number = 14;

/** Download progress ring stroke and icon sizes. `downloads/Parts.kt:115-145`, `title/Save.kt:70-95`. */
export const DOWNLOAD_RING_STROKE: number = 2;
export const DOWNLOAD_RING_INNER_SHARE: number = 0.54;
export const DOWNLOAD_SAVE_ICON: number = 22;
export const DOWNLOAD_SAVE_TOP: number = 8;

/** Cold-start offline Downloads pill on waiting/door screen. `app/Root.kt:170-190`. */
export const OFFLINE_PILL_BOTTOM: number = 24;
export const OFFLINE_PILL_PAD_X: number = 20;
export const OFFLINE_PILL_PAD_Y: number = 12;
export const OFFLINE_PILL_GAP: number = 10;
export const OFFLINE_PILL_ICON: number = 20;
export const OFFLINE_PILL_TYPE: number = 15;
