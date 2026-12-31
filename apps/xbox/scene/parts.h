// Shared Android-TV-matched UI components for Xbox scenes (`apps/android/surfaces/tv/parts/`).
//
// Every pixel constant comes from `surfaces/remote/paint.h` or the matching Android TV file, cited
// at its declaration.
#ifndef STREAMS_XBOX_SCENE_PARTS_H
#define STREAMS_XBOX_SCENE_PARTS_H

#include <cstddef>
#include <cstdint>
#include <string_view>
#include <vector>

#include "../surfaces/remote/keys.h"
#include "../surfaces/remote/place.h"
#include "scene.h"

namespace streams::scene {

// Pill (`parts/Pill.kt`): height 84, horizontal padding 46, icon 34 + 12 gap, 32px Bold.
inline constexpr float kPillHeight = 84.0f;
inline constexpr float kPillPadX = 46.0f;
inline constexpr float kPillIcon = 34.0f;
inline constexpr float kPillIconGap = 12.0f;
inline constexpr float kPillType = 32.0f;

float measurePillWidth(std::string_view label, IconId icon = IconId::None);

// Draws a Pill at logical `(x, y)` (mirrored in RTL) and returns its width.
float drawPill(Frame &frame, float x, float y, std::string_view label, bool focused,
               IconId icon = IconId::None, bool rtl = false, Role role = Role::Pill,
               std::int32_t index = -1);

// Draws a PageHead (`parts/PageHead.kt`: SUB_EDGE=130, title y=74 44px Bold, help y=148 30px).
void drawPageHead(Frame &frame, std::string_view title, std::string_view help, bool rtl);

// Draws a Face (`shared/Face.kt`, `parts/Face.kt`): Accent (or Join for kids) plate, first letter
// ExtraBold at 46% of size, picture overlay, and optional 3px white focus ring (`paint::Row::RING`).
void drawFace(Frame &frame, Rect logical_rect, std::string_view picture, std::string_view name,
              bool kids, float radius, bool focused, bool rtl, Role role = Role::Avatar,
              std::int32_t index = -1);

// Draws the shared 10-column QWERTY keyboard (`parts/Keyboard.kt`, `paint::Key`).
// Keyboard letters remain LTR in every language (`keys.h`: "qwerty is qwerty in every language").
void drawKeyboard(Frame &frame, float logical_x, float logical_y, const streams::keys::Keys &keys,
                  std::string_view cancel_label, std::string_view done_label, bool active,
                  bool rtl);

// Measures and draws a cinema-ticket maturity badge (`AgeTicket.kt`, `AgeLabel.java`).
float measureAgeTicketWidth(std::string_view label, float font_size);
float drawAgeTicket(Frame &frame, float logical_x, float logical_y, std::string_view label,
                    std::string_view tone, float font_size, bool rtl);

// Resolves `AgeInk` colours from a contract tone string (`clear`, `teen`, `adult`, `strict`, or
// fallback `paint::AgeInk::of`).
void ageTicketColors(std::string_view label, std::string_view tone, std::uint32_t &fill,
                     std::uint32_t &ink);

// Draws `Tile.badges` pills (`parts/Badges.java`, `parts/Badge.kt`).
void drawBadges(Frame &frame, float logical_x, float logical_y,
                const std::vector<streams::place::Feed::Card::Mark> &badges, const Context &ctx);

// Face corner radius scaled to `size` (`views/Round.java`: `card * size / 130`).
inline float faceCorner(float size) {
    return static_cast<float>(paint::Corner::card()) * size / 130.0f;
}

// One line of a vertical TV menu (`parts/Menu.kt`).
struct MenuItem {
    std::string_view label;
    IconId icon = IconId::None;
};

// Draws a vertical Menu (`parts/Menu.kt`: 63px height, 6px gap, white focus pill, White@14% kept).
void drawMenu(Frame &frame, float logical_x, float logical_y, float width, const MenuItem *items,
              std::size_t count, int focus, int kept, bool rtl);

// Draws the browse/search/waiting TopBar (`browse/BarView.java`, `paint::TopBar`).
// `focus`: `Feed::WHO_TAB`, `Feed::SEARCH_TAB`, `0..tabs-1`, `Feed::BELL_TAB`, or -1 when unfocused.
void drawTopBar(Frame &frame, const streams::place::Feed &feed, int focus, const Context &ctx);

// Draws a horizontal line of facts separated by 6px muted dots, followed by an optional AgeTicket
// (`parts/Facts.kt`: 24px Bold, 14px dot margin, 20px AgeTicket gap).
void drawFacts(Frame &frame, float logical_x, float logical_y, float max_w,
               const std::string_view *facts, std::size_t count, std::string_view age_label,
               std::string_view age_tone, const Context &ctx);

// Draws the 4-column ticked language grid (`parts/TickGrid.kt`: 8 lines/col, x={212,612,1015,1425}).
void drawTickGrid(Frame &frame, const std::vector<std::string_view> &labels, int ticked, int focus,
                  bool rtl);

// Draws a low left pill for Done / Cancel (`profiles/EditSteps.kt`: SUB_EDGE, 224x61).
void drawLowPill(Frame &frame, float logical_y, std::string_view label, bool focused, bool rtl,
                 std::int32_t index = -1);

// Draws the 4-across scrolling portrait poster grid shared by More Like This and Search
// (`title/PosterGrid.kt`: 296x414, gaps 10x10, culls rows outside [line-1, line+2]).
void drawPosterGrid(Frame &frame, const std::vector<streams::place::Feed::Card> &tiles, int focus,
                    float logical_left, float top_y, const Context &ctx);

} // namespace streams::scene

#endif // STREAMS_XBOX_SCENE_PARTS_H
