// The numbers every drawn thing on the remote surface needs, before any Windows is involved.
//
// Note 223 settles how this app draws on an Xbox: a UWP C++/WinRT app, one window, one swap chain,
// and Win2D's immediate-mode drawing (`CanvasDrawingSession`) over Direct2D. Win2D gives us a
// filled rounded rectangle, a stroked one, a linear gradient with its stops where we put them, a
// text layout and a bitmap -- which is the whole vocabulary of
// `apps/android/surfaces/tv/src/main/java/streams/tv/views/`. What Win2D does *not* give us is
// anything above that: no layout, no reference scale, no easing curve, no brand. A Views surface
// gets those from Android (`GradientDrawable`, `ValueAnimator`, `PathInterpolator`, `density`); an
// immediate-mode surface has to own them.
//
// This file is that ownership, and it is deliberately the part that needs no platform at all:
// integer and float arithmetic over measured numbers, so it is built and checked on whatever
// machine builds the tree. No WinRT, no Win2D, no header that only exists on Windows. The Win2D
// painter above it is five calls per part and is written once a Windows machine exists; it cannot
// be written here and is not guessed at here.
//
// The Java twins, file by file:
//
//     Ref    views/Ref.java        the half-dp reference scale
//     Ink    views/Ink.java        the six brand colours and the three shares
//     Corner views/Round.java      the brand's corners at television size
//     Glide  browse/RowsView.java  the easing curve, and browse/BrowseView.java's 320 ms rise
//     Safe   -- new --             Microsoft's TV-safe band, which Android gave us for free
//
// Every number here is either measured on the Netflix reference, read out of `brand.json`, or
// quoted from a Microsoft page with its date. `paint_test.cpp` holds the brand numbers against
// `brand.json` itself rather than against a second copy, so a brand change cannot pass unnoticed.
#ifndef STREAMS_XBOX_PAINT_H
#define STREAMS_XBOX_PAINT_H

#include <cstdint>
#include <string_view>
#include <vector>

namespace streams::paint {

// The half-dp reference scale. The twin of `views/Ref.java` and of
// `apps/apple/Sources/SurfacesTelevision/Measure.swift`.
//
// Every television lays out at 960 by 540 dp and the screen references measure 1920 by 1080, so a
// reference pixel is half a dp and every measurement in the code stays the number that was
// measured off the capture.
namespace Ref {

// The reference canvas.
constexpr int W = 1920;
constexpr int H = 1080;

// The layout it really draws in, in dp. Not used in the arithmetic below; it is here so the
// derivation reads off the code, as `Ref.java` has it.
constexpr int LAYOUT_W = 960;
constexpr int LAYOUT_H = 540;

// A reference measurement in dp: half of it, exactly, keeping the half.
constexpr float dp(int ref) { return ref / 2.0f; }

// A reference font size, in dp. The twin of `shared/Measure.kt:15`'s `refType`. On Android this is
// sp, so a language can ask for larger text; a Win2D `CanvasTextFormat.FontSize` is in DIPs and
// carries no such multiplier, which is note 223's open item 6.
constexpr float type(int ref) { return ref / 2.0f; }

// A reference measurement in pixels on a screen of this density, rounded as Compose rounds a `Dp`
// and as `Ref.java:px` rounds it: floor(x + 0.5) for a positive value. A sum is converted once,
// never summed after converting -- `px(72 + 904 + 19, d)`, not three roundings added.
int px(int ref, float density);

// What one reference pixel is on an Xbox, which is the number that made this surface portable.
//
// Microsoft: "Xbox One renders your app at 1080p (1920 x 1080 pixels)" and "UWP apps will always
// scale to 1080p", and "they are scaled at a default of 200% for XAML apps". A UWP app therefore
// lays out in 960 x 540 effective pixels over a 1920 x 1080 panel. Our reference pixel is half a
// dp and an effective pixel is a dp, so:
//
//     one reference pixel  =  one physical pixel on an Xbox, exactly
//     one effective pixel  =  two reference pixels
//
// Source: Designing for Xbox and TV,
// https://learn.microsoft.com/en-us/windows/uwp/xbox-apps/designing-for-tv (ms.date 2020-09-24,
// updated_at 2026-03-13, read 2026-11-12). The page is archived (`is_archived: true`) and is the
// only Microsoft page that states the figure.
constexpr float XBOX_SCALE = 2.0f;

// A reference measurement in Win2D's own unit, device-independent pixels, at Xbox's 200% scale.
// This is `dp`, named for where it is used: a `CanvasDrawingSession` takes DIPs.
constexpr float dip(int ref) { return dp(ref); }

} // namespace Ref

// The brand's colours, as the 0xAARRGGBB integers a painter draws with. The twin of
// `views/Ink.java`, whose own comment explains why a second home is safe when a test holds it: the
// test here reads `brand.json` and no Java at all, so this is a reading of the brand rather than a
// copy of a copy.
namespace Ink {

// The page behind everything. `brand.json` colors.background.
constexpr std::uint32_t BACK = 0xFF141414u;

// A panel lifted off the page: the hero. colors.surface.
constexpr std::uint32_t PLATE = 0xFF181818u;

// A tile before its artwork arrives. colors.raised.
constexpr std::uint32_t RAISED = 0xFF262626u;

// Words that are not the point: a fact, a dot between facts. colors.muted.
constexpr std::uint32_t MUTED = 0xFFA3A3A3u;

// A profile's plate. colors.accent.
constexpr std::uint32_t ACCENT = 0xFF2F6BFFu;

// A kid's profile plate. colors.join.
constexpr std::uint32_t JOIN = 0xFFE5352Bu;

// White at a share of its strength, the share given in hundredths. `Ink.java:white`.
//
// Hundredths and not a float for the reason `Ink.java` gives: `white(28)` is the 0.28 written at
// `tv/browse/HeroCard.kt:57`, so a reader finds the measurement on the line. The rounding is
// Compose's, to the nearest 255th.
std::uint32_t white(int hundredths);

// Black at a share of its strength: the two shades over the hero, the plate behind a badge.
std::uint32_t black(int hundredths);

// A colour at a share of the strength it already has, for a whole row or card drawn dim.
std::uint32_t dim(std::uint32_t color, int hundredths);

// The four channels, for a painter that wants floats. Win2D takes a `Windows::UI::Color`, which is
// four bytes, so these exist for a Direct2D `D2D1_COLOR_F` and for a test, not for Win2D itself.
constexpr std::uint8_t alphaOf(std::uint32_t c) { return static_cast<std::uint8_t>(c >> 24); }
constexpr std::uint8_t redOf(std::uint32_t c) { return static_cast<std::uint8_t>(c >> 16); }
constexpr std::uint8_t greenOf(std::uint32_t c) { return static_cast<std::uint8_t>(c >> 8); }
constexpr std::uint8_t blueOf(std::uint32_t c) { return static_cast<std::uint8_t>(c); }

} // namespace Ink

// The brand's corners at television size, in reference pixels. The twin of `views/Round.java`,
// which reads them from `BuildConfig` and scales them; here they are read from `brand.json` at
// build time and scaled by the same rule.
namespace Corner {

// How much larger a corner is on a television than on a phone. `tv/app/Round.kt:18`.
constexpr float TV_SCALE = 1.5f;

// A brand corner at television size, rounded as `Round.kt:20` rounds it.
int tv(int brand);
int button();
int compact();

// Posters, stills, episode pictures, the picture grid. brand.json shape.card_radius.
int card();

// The hero, the landing cards, menus, panels. shape.panel_radius.
int panel();

// Fields, boxes of text, the code plate, PIN boxes. shape.field_radius.
int field();

// Keys and letters: smaller than a field. `Round.kt:37`'s two thirds.
int key();

// Badges and small labels. `Round.kt:40`'s half.
int chip();

// A corner that sits inside another, `inset` from its edge. `Round.kt:43`.
int inside(int outer, int inset);

// The page margin on a television, left and right, in reference pixels. `Round.kt:50`. One number,
// written once, which is what makes it changeable.
constexpr int PAGE_EDGE = 72;

// Pages without the top bar keep their words on this column. `Round.kt:53`.
constexpr int SUB_EDGE = 130;

} // namespace Corner

// A grid of portrait posters: More Like This, and the rows a profile picture is chosen from.
//
// The twin is `title/PosterGrid.kt:27-32`. These are the only numbers on this surface that are
// neither the brand's nor the Netflix reference's: `reference/netflix-on-the-tv.md` measures rows,
// tiles and the episodes screen and never a poster grid, so what a line holds is our own layout
// and is written here once. The brand file has nothing to say about it either.
//
// What the test can hold them to is that they fit: `across` is the arithmetic that decides how
// many posters a line takes, and ACROSS is the answer it gives for the page below. A poster box
// changed without the count changing fails there rather than at a torn edge on a television.
namespace Grid {

// The poster box and the gaps between them, in reference pixels. `PosterGrid.kt:29-32`.
constexpr int WIDE = 296;
constexpr int HIGH = 414;
constexpr int GAP_X = 10;
constexpr int GAP_Y = 10;

// Where the More Like This grid starts, to the right of the title's own name.
// `title/MoreLike.kt:47` and `MoreLike.swift:18`.
constexpr int LEFT = 566;

// How many posters a line holds. `PosterGrid.kt:27`, and the number `title.h`'s grid is given.
constexpr int ACROSS = 4;

// How many posters fit in a line that starts at `left`, keeping the page's right margin. The last
// poster in a line has no gap after it, so n posters are n boxes and n-1 gaps.
int across(int left);

} // namespace Grid

// The keyboard's box, in reference pixels: the keys, the panel round them, and the two buttons at
// the foot.
//
// **Not measured.** `reference/netflix-on-the-tv.md` measures a top bar, a row screen, a tile, the
// focused band, the artwork swap, a Top 10 row and the episodes screen, and **no keyboard at all**.
// So unlike the four figures the README quotes, nothing here is scored against Netflix: these are
// this surface's own numbers, taken from the two television twins that already draw a keyboard
// (`parts/Keyboard.kt:25-28, 78-99` and `parts/Keyboard.swift:4-7, 118-134`), and they are written
// here rather than in `keys.h` because `keys.h` is a key map and these are what a painter needs.
//
// What `keys.h` keeps is the shape of the grid -- ten columns, six rows, five columns to a button
// -- because that is a property of the letter tables it holds and not of how wide a key is drawn.
// What is here is how large each of those is on a screen. `paint_test.cpp` holds the two against
// each other rather than against a measurement: a panel that stopped holding its own grid fails
// there, which is the only kind of check a number with no measurement behind it can be given.
namespace Key {

// A key's side, and the distance to the next one, which is the key plus the gap between them.
constexpr int SIDE = 63;
constexpr int STEP = 66;

// The panel the whole thing sits in, and where the first key starts inside it.
constexpr int PANEL_W = 722;
constexpr int PANEL_H = 476;
constexpr int INSET_X = 30;
constexpr int INSET_Y = 29;

// The two buttons at the foot, which are pills rather than keys: their own height, their own top,
// and where the right hand one starts.
constexpr int BUTTON_W = 327;
constexpr int BUTTON_H = 62;
constexpr int BUTTON_TOP = 356;
constexpr int BUTTON_X = 331;

// How wide a key covering `span` columns is drawn: the columns it spans, less the one gap that
// falls past its right hand edge. `Keyboard.kt:85`.
constexpr int wide(int span) { return span * STEP - (STEP - SIDE); }

// Where a key at `column` starts, and a row at `row` sits, inside the panel's inset.
constexpr int left(int column) { return column * STEP; }
constexpr int top(int row) { return row * STEP; }

} // namespace Key

// Microsoft's TV-safe band, in reference pixels, and whether a part is inside it.
//
// This is the one part of the drawing that Android handed us and an Xbox will not. On a television
// Android gives an app the whole panel and the launcher's own overscan guidance; a UWP app instead
// gets a window that the system has already inset, unless it asks for the whole panel with
// `ApplicationView::SetDesiredBoundsMode(ApplicationViewBoundsMode::UseCoreWindow)` -- and having
// asked, it owns the margin itself. So the margin becomes arithmetic in the surface, and it is
// here.
//
// Microsoft, on the same archived page as `Ref::XBOX_SCALE`: "we recommend that you draw only
// non-essential visuals within 5% of the screen edges ... you should avoid putting essential UI in
// the following areas: 27 epx from the top and bottom, 48 epx from the left and right sides".
// An effective pixel is two reference pixels, so:
namespace Safe {

// 27 effective pixels, doubled. Essential UI should stay below this from the top and above it from
// the bottom.
constexpr int TOP = 54;
constexpr int BOTTOM = 54;

// 48 effective pixels, doubled.
constexpr int LEFT = 96;
constexpr int RIGHT = 96;

// Is a part, given in reference pixels on the 1920 by 1080 canvas, clear of the band?
bool holds(int x, int y, int wide, int high);

// How far into the band a part reaches, or 0 when it is clear. Positive means over the line, in
// reference pixels; a surface that chooses to overhang (a row drawn to the edge) can say by how
// much rather than pretend it does not.
int over(int x, int y, int wide, int high);

} // namespace Safe

// The surface's one easing curve, and the row rise it drives.
//
// `browse/RowsView.java:57` is `PathInterpolator(0.22f, 0.61f, 0.2f, 1f)` and
// `tv/browse/Browse.kt` holds the same four numbers as a Compose `CubicBezierEasing`. Both are the
// same primitive: a unit cubic Bezier from (0,0) to (1,1) with those two control points, read as
// y for a given x.
//
// It is here because Win2D has no easing and no animator. `CanvasDrawingSession` draws what it is
// told, now; every frame of the 320 ms rise is a position this function computes. On Android the
// toolkit owned the clock and the curve, and on an immediate-mode surface the surface owns both.
namespace Glide {

// The four control-point coordinates, as the two files hold them.
constexpr float X1 = 0.22f;
constexpr float Y1 = 0.61f;
constexpr float X2 = 0.20f;
constexpr float Y2 = 1.00f;

// y at x, for x in [0, 1] and clamped outside it.
//
// Solved by bisection on the curve's own x, to 1/65536 of the parameter, which is a stated method
// rather than a borrowed one: `PathInterpolator` flattens the path into line segments and
// Compose's `CubicBezierEasing` runs a Newton iteration, so the three agree on the shape and may
// differ in the last fraction of a pixel. Note 223 records that as an assumption, not a
// measurement: nothing in this tree has compared them on a screen.
float at(float x);

// How far a row has still to travel, in reference pixels, `elapsed` milliseconds into the rise.
//
// `browse/BrowseView.java:47` holds RISE = 810 and `:50` holds RISE_MS = 320: the row arriving
// slides up from 810 reference pixels below its place and the row leaving slides out the same way,
// both on this curve. The sign is the caller's -- `BrowseView:196` decides which way from which
// way the focus went -- so this returns the distance remaining and never a direction.
constexpr int RISE = 810;
constexpr int RISE_MS = 320;

// At 0 ms this is RISE and at RISE_MS or later it is 0, so a painter can translate by it directly.
float remaining(int elapsedMs);

} // namespace Glide

// ------------------------------------------------------------------ Television layout (1920x1080)
//
// Measured off the Netflix television reference (`reference/netflix-on-the-tv.md`) and shared
// across the television surfaces (Android TV, Apple TV, Roku, Xbox). Every figure is in 1920x1080
// reference pixels; on Xbox at 200% UWP scale, one reference pixel is one physical pixel and
// `Ref::dip(n)` is `n / 2.0f`.

namespace TopBar {

constexpr int MID = 68;
constexpr int HIGH = 64;
constexpr int FACE = 48;
constexpr int CARET = 22;
constexpr int CARET_GAP = 16;
constexpr int COUNT_HIGH = 32;
constexpr int SEARCH_X = 539;
constexpr int TABS_X = 609;
constexpr int TAB_GAP = 8;
constexpr int TAB_INSET = 32;
constexpr int TAB_TYPE = 26;
constexpr int TAB_LIMIT = 6;
constexpr int MARK_X = Ref::W - Corner::PAGE_EDGE - HIGH;
constexpr int BELL_X = MARK_X - TAB_GAP - HIGH;

} // namespace TopBar

namespace Hero {

constexpr int X = Corner::PAGE_EDGE;
constexpr int Y = 143;
constexpr int WIDE = Ref::W - 2 * Corner::PAGE_EDGE;
constexpr int HIGH = 767;
constexpr int INSET = 30;
constexpr int FOOT = 34;
constexpr int COLUMN = 760;
constexpr int EDGE = 2;
constexpr int EDGE_SHARE = 28;
constexpr int SHADE_FROM = 55;
constexpr int SHADE_STRENGTH = 55;
constexpr int PILL_HIGH = 84;
constexpr int PILL_INSET = 46;
constexpr int PILL_GAP = 16;
constexpr int MORE_FILL_SHARE = 30;

} // namespace Hero

namespace Row {

constexpr int TILE_WIDE = 311;
constexpr int TILE_HIGH = 504;
constexpr int CARD_WIDE = 904;
constexpr int CARD_HIGH = 508;
constexpr int GUTTER = 17;
constexpr int STEP = TILE_WIDE + GUTTER;
constexpr int CARD_GUTTER = 19;
constexpr int CARD_X = Corner::PAGE_EDGE;
constexpr int CARD_Y = 200;
constexpr int POSTER_Y = 202;
constexpr int AHEAD_X = CARD_X + CARD_WIDE + CARD_GUTTER;
constexpr int BEHIND_X = -264;
constexpr int BEHIND_SHARE = 55;
constexpr int OUTLINE = 3;
constexpr int NAME_Y = 146;
constexpr int FACTS_Y = 728;
constexpr int STORY_Y = 768;
constexpr int STORY_WIDE = 990;
constexpr int STORY_LINES = 2;
constexpr int NEXT_NAME_UNDER_HERO = 946;
constexpr int NEXT_TOP_UNDER_HERO = 1001;
constexpr int NEXT_NAME_UNDER_CARD = 944;
constexpr int NEXT_TOP_UNDER_CARD = 998;
constexpr int NEXT_ROW_SHARE = 50;
// Continue Watching progress track uses the brand accent role (`brand.json` colors.accent), never
// the signed-out join colour (`Ink::JOIN`). Height matches `Cards.java:125` and Roku `numbers.ts`.
constexpr int PROGRESS_HIGH = 6;
constexpr int PROGRESS_TRACK_SHARE = 30;
constexpr std::uint32_t PROGRESS_COLOR = Ink::ACCENT;
constexpr int SLIDE_MS = 240;
constexpr int FADE_MS = 200;

} // namespace Row

namespace Top10 {

constexpr int GUTTER = 146;
constexpr int STEP = Row::TILE_WIDE + GUTTER;
constexpr int LEAD = 194;
constexpr int RANK_HIGH = 232;
constexpr int RANK_GAP = 8;
constexpr int RANK_WIDE = GUTTER - RANK_GAP;
constexpr int RANK_TOP = Row::CARD_Y;
constexpr int AHEAD_X = LEAD + Row::CARD_WIDE + GUTTER;

} // namespace Top10

namespace TitlePage {

constexpr int LOGO_X = Corner::PAGE_EDGE;
constexpr int LOGO_Y = 26;
constexpr int LOGO_HIGH = 200;
constexpr int FACTS_Y = 244;
constexpr int STORY_Y = 300;
constexpr int STORY_WIDE = 820;
constexpr int STORY_TYPE = 28;
constexpr int STORY_LINE = 38;
constexpr int STORY_LINES = 3;
// The cast and makers lines under the story: the gap above them, their type and line height.
// `TitlePage.kt` CREDITS_*.
constexpr int CREDITS_GAP = 10;
constexpr int CREDITS_TYPE = 22;
constexpr int CREDITS_LINE = 30;
constexpr int REACTIONS_X = Corner::PAGE_EDGE + 18;
constexpr int REACTIONS_Y = 504;
constexpr int REACTION_SIZE = 64;
constexpr int REACTION_STEP = 90;
constexpr int MENU_Y = 581;
constexpr int MENU_WIDE = 570;
constexpr int MENU_HIGH = 63;

} // namespace TitlePage

namespace Episodes {

constexpr int STILL_X = 775;
constexpr int STILL_Y = 138;
constexpr int STILL_WIDE = 459;
constexpr int STILL_HIGH = 261;
constexpr int CARD_STEP = 284;
constexpr int WORDS_X = 1268;
constexpr int WORDS_WIDE = 580;
constexpr int SEASON_Y = 346;
constexpr int SEASON_WIDE = 546;
constexpr int SEASON_HIGH = 63;

} // namespace Episodes

namespace Profile {

constexpr int MARK_X = 190;
constexpr int MARK_Y = 44;
constexpr int COLUMN_Y = 168;
constexpr int ROW_GAP = 26;
constexpr int FACE_LARGE = 194;
constexpr int FACE_SMALL = 130;
constexpr int FACE_LARGE_X = 193;
constexpr int FACE_SMALL_X = 225;
constexpr int FACE_BORDER = 4;
constexpr int PENCIL_X = 111;
constexpr int PENCIL_SIZE = 56;
constexpr int NAME_X = 420;
constexpr int FEATURE_X = 480;
constexpr int MENU_WIDE = 470;
constexpr int MENU_X = 38;
constexpr int MENU_Y = 14;
constexpr int MENU_LINE_HIGH = 84;
constexpr int MENU_FACE = 60;
constexpr int MENU_INSET = 12;
constexpr int MENU_SCRIM_SHARE = 55;

} // namespace Profile

namespace Watch {

constexpr int TOP_X = 120;
constexpr int TOP_Y = 112;
constexpr int TOP_SIZE = 72;
constexpr int TOP_STEP = 124;
constexpr int TOP_LABEL_Y = 196;
constexpr int AGE_Y = 252;
constexpr int LOGO_X = 122;
constexpr int LOGO_Y = 452;
constexpr int RATE_Y = 596;
constexpr int RATE_HIGH = 62;
constexpr int PLAY_X = 262;
constexpr int PLAY_Y = 874;
constexpr int PLAY_SIZE = 78;
constexpr int BAR_X = 476;
constexpr int BAR_Y = 910;
constexpr int BAR_WIDE = 1052;
constexpr int BAR_HIGH = 6;
constexpr int STRIP_Y = 958;
constexpr int STRIP_HIGH = 54;

} // namespace Watch

namespace Door {

constexpr int CARD_X = Corner::PAGE_EDGE;
constexpr int CARD_Y = 169;
constexpr int CARD_WIDE = 1542;
constexpr int CARD_HIGH = 864;
constexpr int CARD_STEP = 1581;
constexpr int NEXT_PEEK_X = CARD_X + CARD_STEP;
constexpr int EDGE = 3;

} // namespace Door

// Settings and Get Help layout shared across all four television surfaces (`Settings.kt`,
// `Settings.swift`, `GetHelp.kt`, `GetHelp.swift`, Roku `SETTINGS_LAYOUT` / `HELP_LAYOUT`):
// boxless right panes directly on `Ink::BACK`, white capsule pill focus.
namespace Settings {

constexpr int HEADING_Y = 60;
constexpr int INTRO_Y = 126;
constexpr int FIRST_LINE = 262;
constexpr int MENU_WORDS = 36;
constexpr int RAIL_X = Corner::SUB_EDGE - MENU_WORDS;
constexpr int RAIL_WIDE = 480;
constexpr int RAIL_ROW_HIGH = 63;
constexpr int RAIL_STEP = 69;
constexpr int PANE_X = 700;
constexpr int PANE_WIDE = 1080;
constexpr int ROW_HIGH = 68;
constexpr int ROW_STEP = 78;
constexpr int ROW_INSET_X = 32;

} // namespace Settings

namespace Help {

constexpr int HEADING_Y = 60;
constexpr int RAIL_X = Corner::SUB_EDGE - Settings::MENU_WORDS;
constexpr int RAIL_Y = 136;
constexpr int RAIL_WIDE = 560;
constexpr int RAIL_ROW_HIGH = 63;
constexpr int RAIL_STEP = 69;
constexpr int RAIL_ICON_X = 33;
constexpr int RAIL_WORDS_X = 90;
constexpr int PANE_X = 720;
constexpr int PANE_Y = 136;
constexpr int PANE_WIDE = 1040;
constexpr int FACT_HEAD_TO_VALUE = 48;
constexpr int FACT_STEP = 118;

} // namespace Help

// Full-width notification cards (`NoticesView.java`, `Notices.swift`, Roku `NOTIFICATIONS_LAYOUT`):
// heading only (no unread-count subtitle), rounded 1660x261 cards with full-card 3 px white focus.
namespace Notifications {

constexpr int HEADING_Y = 74;
constexpr int FIRST_Y = 203;
constexpr int CARD_X = Corner::SUB_EDGE;
constexpr int CARD_WIDE = Ref::W - 2 * Corner::SUB_EDGE;
constexpr int STILL_WIDE = 459;
constexpr int STILL_HIGH = 261;
constexpr int GAP = 25;
constexpr int STEP = STILL_HIGH + GAP;
constexpr int WORDS_AT = STILL_WIDE + GAP;
constexpr int WORDS_WIDE = CARD_WIDE - WORDS_AT - GAP;
constexpr int EDGE = 3;

} // namespace Notifications

// Maturity rating ticket tones (`AgeInk.kt` / Roku `AGE_INK`). Each pair meets >= 4.5:1 contrast.
namespace AgeInk {

struct Pair {
    std::uint32_t fill = 0;
    std::uint32_t ink = 0;

    bool operator==(const Pair &other) const { return fill == other.fill && ink == other.ink; }
};

constexpr Pair GREEN{0xFF00A826u, 0xFF0B0B0Cu};
constexpr Pair YELLOW{0xFFF5A800u, 0xFF0B0B0Cu};
constexpr Pair ORANGE{0xFFF05A1Au, 0xFF0B0B0Cu};
constexpr Pair PINK{0xFFEB287Fu, 0xFF0B0B0Cu};
constexpr Pair RED{0xFFDC1420u, 0xFFFFFFFFu};
constexpr Pair DARK_RED{0xFF7F1D1Du, 0xFFFFFFFFu};
constexpr Pair BLUE{0xFF0060CFu, 0xFFFFFFFFu};
constexpr Pair GREY{0xFF6B6B72u, 0xFFFFFFFFu};

constexpr int TICKET_TYPE = 20;
constexpr int TICKET_BEFORE = 20;
constexpr int TICKET_HIGH = 34;
constexpr int TICKET_MIN_WIDE = 48;
constexpr int TICKET_BESIDE = 17;
constexpr float TICKET_NOTCH = 5.6f; // 0.28 * TICKET_TYPE (`TicketPlate.kt:97`)
constexpr int TICKET_CORNER = 2;
constexpr int TICKET_RIM_SHARE = 55;

Pair ofLabel(std::string_view label);
Pair ofTone(std::string_view tone, std::string_view label = {});

} // namespace AgeInk

// Mirroring and row tile placement for LTR and RTL (Arabic/Hebrew) layouts on the 1920x1080 canvas.
namespace Rtl {

constexpr int across(int x, int wide, bool rtl, int frame = Ref::W) {
    return rtl ? (frame - x - wide) : x;
}

struct TilePlace {
    int index = 0;
    int x = 0;
    int y = 0;
    int wide = 0;
    int high = 0;
    bool open = false;
    bool outline = false;
    int rank = 0;
    int rank_x = 0;
    int alpha_share = 100;
};

// Computes visible tile positions for the pinned row band (standard or Top 10, LTR or RTL).
// When `row_focused` is false (e.g. focus moved to the top bar on a hero-less page), the open card
// stays wide so the row does not jump, and `outline` is false so no dual focus ring appears.
std::vector<TilePlace> rowPlaces(int count, int at, bool rtl, bool ranked,
                                 bool row_focused = true);
void rowPlacesInto(int count, int at, bool rtl, bool ranked, bool row_focused,
                   std::vector<TilePlace> &out);

// Computes visible closed-poster positions for the peeking next row below the Hero or open row.
std::vector<TilePlace> nextRowPlaces(int count, int at, bool rtl, bool ranked, int top_y);
void nextRowPlacesInto(int count, int at, bool rtl, bool ranked, int top_y,
                       std::vector<TilePlace> &out);

} // namespace Rtl

} // namespace streams::paint

#endif // STREAMS_XBOX_PAINT_H
