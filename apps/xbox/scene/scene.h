// Platform-free 2D scene command list for Xbox screens (C++20, no platform headers).
//
// Every screen builder takes its state machine + flattened page data + elapsed time and appends
// flat draw commands into a reusable `Frame` buffer in 1920x1080 reference coordinates
// (`paint::Ref::W` x `paint::Ref::H`). Both the macOS CoreGraphics/CoreText preview tool and the
// Windows Direct2D/DirectWrite painter consume this exact list.
//
// Performance contract:
//  * One `Frame` is reused between frames via `reset()`, keeping vector capacities.
//  * Commands store string spans (`Span { offset, length }`) inside `Frame::strings` rather than
//    per-command `std::string` objects, so redrawing a frame while focus moves performs zero heap
//    allocations once warmed up.
//  * Off-screen rows and tiles are culled before emission.
#ifndef STREAMS_XBOX_SCENE_H
#define STREAMS_XBOX_SCENE_H

#include <cstddef>
#include <cstdint>
#include <initializer_list>
#include <map>
#include <string>
#include <string_view>
#include <vector>

#include "../surfaces/remote/paint.h"
#include "icons.h"

namespace streams::scene {

struct Rect {
    float x = 0.0f;
    float y = 0.0f;
    float w = 0.0f;
    float h = 0.0f;

    constexpr float right() const { return x + w; }
    constexpr float bottom() const { return y + h; }
    constexpr bool empty() const { return w <= 0.0f || h <= 0.0f; }

    constexpr bool intersects(const Rect &other) const {
        return x < other.right() && right() > other.x && y < other.bottom() && bottom() > other.y;
    }

    constexpr bool inside(const Rect &bounds) const {
        return x >= bounds.x && y >= bounds.y && right() <= bounds.right() &&
               bottom() <= bounds.bottom();
    }
};

// Reference canvas and television safe area (`paint::Ref`, `paint::Safe`).
inline constexpr std::uint32_t kWhite = 0xFFFFFFFFu;
inline constexpr std::uint32_t kBlack = 0xFF000000u;
inline constexpr Rect CanvasRect{0.0f, 0.0f, static_cast<float>(paint::Ref::W),
                                 static_cast<float>(paint::Ref::H)};
inline constexpr Rect SafeRect{
    static_cast<float>(paint::Safe::LEFT),
    static_cast<float>(paint::Safe::TOP),
    static_cast<float>(paint::Ref::W - paint::Safe::LEFT - paint::Safe::RIGHT),
    static_cast<float>(paint::Ref::H - paint::Safe::TOP - paint::Safe::BOTTOM),
};

// Mirrors a horizontal rectangle across the 1920px reference canvas when `rtl` is true.
constexpr Rect mirrorX(Rect r, bool rtl) {
    if (!rtl) return r;
    r.x = static_cast<float>(paint::Ref::W) - (r.x + r.w);
    return r;
}

// Mirrors a child rectangle horizontally inside `container` when `rtl` is true.
constexpr Rect mirrorInside(Rect container, Rect child, bool rtl) {
    if (!rtl) return child;
    float local_x = child.x - container.x;
    child.x = container.right() - (local_x + child.w);
    return child;
}

// Non-owning slice into `Frame::strings`.
struct Span {
    std::uint32_t offset = 0;
    std::uint32_t length = 0;

    constexpr bool empty() const { return length == 0; }
};

enum class Kind : std::uint8_t {
    FillRect,
    StrokeRect,
    LinearGradient,
    Picture,
    Text,
    Icon,
    Ticket,
    PushClip,
    PopClip,
    PushOpacity,
    PopOpacity,
};

enum class Weight : std::uint8_t { Normal, Medium, Bold, ExtraBold };
enum class Align : std::uint8_t { Start, Center, End };
enum class VAlign : std::uint8_t { Top, Center, Bottom };
enum class Crop : std::uint8_t { Cover, Contain };

// Semantic role tag for scene inspection and tests; painters ignore it.
enum class Role : std::uint8_t {
    None,
    Background,
    Backdrop,
    Scrim,
    FocusRing,
    Tile,
    TopBarItem,
    MenuItem,
    Pill,
    KeyCap,
    Button,
    Heading,
    Body,
    Credit,
    Badge,
    AgeTicket,
    ProgressTrack,
    ProgressFill,
    Subtitle,
    Icon,
    Card,
    Dialog,
    Avatar,
    BrandMark,
    Logo,
    RankNumeral,
};

struct GradientStop {
    float offset = 0.0f;
    std::uint32_t color = 0;
};

struct Command {
    Kind kind = Kind::FillRect;
    Role role = Role::None;
    std::int32_t index = -1;
    bool focused = false;

    Rect rect{};
    float radius = 0.0f;
    std::uint32_t color = 0;

    // StrokeRect / Ticket
    float stroke_width = 0.0f;
    std::uint32_t secondary_color = 0; // Ticket ink or Picture fallback fill

    // LinearGradient (normalised 0..1 inside `rect`)
    float x0 = 0.0f;
    float y0 = 0.0f;
    float x1 = 0.0f;
    float y1 = 1.0f;
    std::uint32_t stop_offset = 0;
    std::uint32_t stop_count = 0;

    // Picture / Text / Ticket
    Span span{};
    Crop crop = Crop::Cover;
    float opacity = 1.0f;

    // Text
    float font_size = 24.0f;
    Weight weight = Weight::Normal;
    std::int32_t max_lines = 1;
    Align align = Align::Start;
    VAlign valign = VAlign::Center;
    bool ellipsis = true;
    bool rtl = false;

    // Icon
    IconId icon = IconId::None;
    bool flip_rtl = false;
};

// Shared inputs handed to every screen builder.
struct Context {
    const std::map<std::string, std::string> *words = nullptr;
    std::string_view server;
    std::string_view language = "en";
    std::string_view brand;
    std::string_view today;
    bool rtl = false;
    std::int64_t time_ms = 0;
    // True ONLY while the last press came from a controller (hidden on media remote input).
    bool show_controller_hints = false;
};

// Zero-allocation lookup into `ctx.words`.
std::string_view word(const Context &ctx, std::string_view key);

// Deterministic reference width estimate (in 1080p reference pixels) for layout of pills, tabs,
// badges, and fact rows without requiring platform font APIs in the scene layer.
float measureTextWidth(std::string_view utf8, float font_size, Weight weight);

// Reusable command buffer for one rendered frame.
class Frame {
public:
    Frame();

    // Clears commands, stops, and string arena while keeping their allocated capacity.
    void reset();

    // Pre-allocates arena capacities to guarantee zero heap allocations during interaction.
    void reserve(std::size_t commands, std::size_t stops, std::size_t string_bytes);

    Span intern(std::string_view s);
    std::string_view view(Span s) const;

    // Appends formatted integer without heap allocation (base 10).
    Span internInt(std::int64_t value);

    // Appends `a` + `b` into the string arena without heap allocation.
    Span internJoin(std::string_view a, std::string_view b);
    Span internJoin3(std::string_view a, std::string_view b, std::string_view c);
    // Replaces `{hole}` in `pattern` with `value` inside the string arena without heap allocation.
    Span internFill(std::string_view pattern, std::string_view hole, std::string_view value);

    void fillRect(Rect r, float radius, std::uint32_t color, Role role = Role::None,
                  std::int32_t index = -1, bool focused = false);

    void strokeRect(Rect r, float radius, std::uint32_t color, float stroke_width,
                    Role role = Role::None, std::int32_t index = -1, bool focused = false);

    void linearGradient(Rect r, float radius, float x0, float y0, float x1, float y1,
                        const GradientStop *stops, std::size_t count, Role role = Role::Scrim);

    void linearGradient(Rect r, float radius, float x0, float y0, float x1, float y1,
                        std::initializer_list<GradientStop> stops, Role role = Role::Scrim);

    void picture(Rect r, std::string_view url, Crop crop, float radius, float opacity = 1.0f,
                 std::uint32_t fallback = paint::Ink::PLATE, Role role = Role::None,
                 std::int32_t index = -1, bool focused = false);

    void pictureSpan(Rect r, Span url, Crop crop, float radius, float opacity = 1.0f,
                     std::uint32_t fallback = paint::Ink::PLATE, Role role = Role::None,
                     std::int32_t index = -1, bool focused = false);

    void text(Rect r, std::string_view utf8, float font_size, Weight weight, std::uint32_t color,
              int max_lines = 1, Align align = Align::Start, VAlign valign = VAlign::Center,
              bool ellipsis = true, bool rtl = false, Role role = Role::None,
              std::int32_t index = -1, bool focused = false);

    void textSpan(Rect r, Span utf8, float font_size, Weight weight, std::uint32_t color,
                  int max_lines = 1, Align align = Align::Start, VAlign valign = VAlign::Center,
                  bool ellipsis = true, bool rtl = false, Role role = Role::None,
                  std::int32_t index = -1, bool focused = false);

    void icon(Rect r, IconId id, std::uint32_t color, bool flip_rtl = false,
              Role role = Role::Icon, std::int32_t index = -1, bool focused = false);

    // Cinema-ticket age mark (`TicketPlate` in `AgeTicket.kt`).
    void ticket(Rect r, std::string_view label, float font_size, std::uint32_t fill,
                std::uint32_t ink, Role role = Role::AgeTicket);

    void pushClip(Rect r, float radius);
    void popClip();

    void pushOpacity(float alpha);
    void popOpacity();

    const std::vector<Command> &commands() const { return commands_; }
    const std::vector<GradientStop> &stops() const { return stops_; }
    const std::vector<char> &strings() const { return strings_; }

    // Reusable scratch buffer for row placement (`paint::Rtl::rowPlacesInto`).
    std::vector<paint::Rtl::TilePlace> &tileScratch() { return tile_scratch_; }

private:
    std::vector<Command> commands_;
    std::vector<GradientStop> stops_;
    std::vector<char> strings_;
    std::vector<paint::Rtl::TilePlace> tile_scratch_;
};

// Utility for unit tests: verifies PushClip/PopClip and PushOpacity/PopOpacity are balanced.
bool clipsAndOpacityBalanced(const Frame &frame);

// Utility for unit tests: counts commands with `focused == true` and optional matching `role`.
int countFocused(const Frame &frame, Role role = Role::None);

} // namespace streams::scene

#endif // STREAMS_XBOX_SCENE_H
