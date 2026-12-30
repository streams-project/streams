#include "paint.h"
#include "brand_shape.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <string_view>

namespace streams::paint {

namespace {

// floor(x + 0.5) for a positive value, which is what `Math.round(float)` and Compose's `Dp` to
// pixel conversion both do. `std::lround` rounds half away from zero, which is the same thing on
// the positive side and the side every measurement here is on.
int rounded(float value) { return static_cast<int>(std::lround(value)); }

int clampByte(int v) { return v < 0 ? 0 : (v > 255 ? 255 : v); }

// One colour at one share, rounded as Compose rounds an alpha: to the nearest 255th.
// `Ink.java:shade`.
std::uint32_t shade(std::uint32_t rgb, int hundredths) {
    int alpha = clampByte(rounded(255.0f * hundredths / 100.0f));
    return (static_cast<std::uint32_t>(alpha) << 24) | (rgb & 0x00FFFFFFu);
}

} // namespace

namespace Ref {

int px(int ref, float density) { return rounded(dp(ref) * density); }

} // namespace Ref

namespace Ink {

std::uint32_t white(int hundredths) { return shade(0xFFFFFFu, hundredths); }

std::uint32_t black(int hundredths) { return shade(0x000000u, hundredths); }

std::uint32_t dim(std::uint32_t color, int hundredths) {
    int alpha = clampByte(rounded(static_cast<float>(alphaOf(color)) * hundredths / 100.0f));
    return (static_cast<std::uint32_t>(alpha) << 24) | (color & 0x00FFFFFFu);
}

} // namespace Ink

namespace Corner {

// Inputs generated from brand.json by apps/xbox/shape.py before compiling this unit.
int tv(int brand) { return rounded(brand * TV_SCALE); }

int button() { return tv(shape::button_radius); }
int compact() { return tv(shape::card_radius_compact); }
int card() { return tv(shape::card_radius); }
int panel() { return tv(shape::panel_radius); }
int field() { return tv(shape::field_radius); }

int key() { return field() * 2 / 3; }
int chip() { return tv(shape::chip_radius) / 2; }

int inside(int outer, int inset) {
    int inner = outer - inset;
    return inner > chip() ? inner : chip();
}

} // namespace Corner

namespace Grid {

int across(int left) {
    // The room from `left` to the page's right margin, which is the one margin a grid keeps: it is
    // drawn inside the page, not to the edge of the panel.
    int room = (Ref::W - Corner::PAGE_EDGE) - left;
    int count = 0;
    // One more poster is one more box and one more gap, except the first, which has no gap before
    // it.
    while ((count + 1) * WIDE + count * GAP_X <= room) {
        count += 1;
    }
    return count;
}

} // namespace Grid

namespace Safe {

int over(int x, int y, int wide, int high) {
    int worst = 0;
    int edges[4] = {
        LEFT - x,                      // how far past the left line the part starts
        TOP - y,                       // past the top line
        (x + wide) - (Ref::W - RIGHT), // past the right line
        (y + high) - (Ref::H - BOTTOM) // past the bottom line
    };
    for (int edge : edges) {
        if (edge > worst) {
            worst = edge;
        }
    }
    return worst;
}

bool holds(int x, int y, int wide, int high) { return over(x, y, wide, high) == 0; }

} // namespace Safe

namespace Glide {

namespace {

// x and y on the unit cubic Bezier from (0,0) to (1,1) at parameter t. The two end points are
// fixed, so only the two control points appear.
float bezier(float t, float a, float b) {
    float u = 1.0f - t;
    return 3.0f * u * u * t * a + 3.0f * u * t * t * b + t * t * t;
}

float solveBezierY(float x) {
    float low = 0.0f;
    float high = 1.0f;
    for (int i = 0; i < 16; ++i) {
        float mid = (low + high) * 0.5f;
        if (bezier(mid, X1, X2) < x) {
            low = mid;
        } else {
            high = mid;
        }
    }
    return bezier((low + high) * 0.5f, Y1, Y2);
}

constexpr int LUT_STEPS = 256;

const std::array<float, LUT_STEPS + 1> &glideLut() {
    static const std::array<float, LUT_STEPS + 1> table = [] {
        std::array<float, LUT_STEPS + 1> built{};
        built[0] = 0.0f;
        for (int i = 1; i < LUT_STEPS; ++i) {
            built[static_cast<std::size_t>(i)] =
                solveBezierY(static_cast<float>(i) / static_cast<float>(LUT_STEPS));
        }
        built[LUT_STEPS] = 1.0f;
        return built;
    }();
    return table;
}

} // namespace

float at(float x) {
    if (x <= 0.0f) {
        return 0.0f;
    }
    if (x >= 1.0f) {
        return 1.0f;
    }
    const auto &lut = glideLut();
    const float scaled = x * static_cast<float>(LUT_STEPS);
    const int idx = static_cast<int>(scaled);
    if (idx >= LUT_STEPS) {
        return 1.0f;
    }
    const float frac = scaled - static_cast<float>(idx);
    const float y0 = lut[static_cast<std::size_t>(idx)];
    const float y1 = lut[static_cast<std::size_t>(idx + 1)];
    return y0 + (y1 - y0) * frac;
}

float remaining(int elapsedMs) {
    if (elapsedMs <= 0) {
        return static_cast<float>(RISE);
    }
    if (elapsedMs >= RISE_MS) {
        return 0.0f;
    }
    float done = at(static_cast<float>(elapsedMs) / static_cast<float>(RISE_MS));
    return static_cast<float>(RISE) * (1.0f - done);
}

} // namespace Glide

namespace AgeInk {

namespace {

inline bool isAsciiSpace(unsigned char c) {
    return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\f' || c == '\v';
}

} // namespace

Pair ofLabel(std::string_view label) {
    std::size_t from = 0;
    while (from < label.size() && isAsciiSpace(static_cast<unsigned char>(label[from]))) {
        from += 1;
    }
    std::size_t to = label.size();
    while (to > from && isAsciiSpace(static_cast<unsigned char>(label[to - 1]))) {
        to -= 1;
    }
    const std::size_t len = to - from;
    if (len == 0 || len > 8) {
        return GREY;
    }
    char buf[8];
    for (std::size_t i = 0; i < len; ++i) {
        const unsigned char c = static_cast<unsigned char>(label[from + i]);
        buf[i] = (c >= 'a' && c <= 'z') ? static_cast<char>(c - ('a' - 'A')) : static_cast<char>(c);
    }
    const std::string_view key(buf, len);
    switch (len) {
    case 1:
        if (key == "U" || key == "G") return GREEN;
        if (key == "R") return RED;
        return GREY;
    case 2:
        if (key == "PG" || key == "8+") return YELLOW;
        if (key == "12") return ORANGE;
        if (key == "15") return PINK;
        if (key == "18") return RED;
        return GREY;
    case 3:
        if (key == "ALL") return GREEN;
        if (key == "12A" || key == "12+") return ORANGE;
        if (key == "15+") return PINK;
        if (key == "16+" || key == "18+") return RED;
        if (key == "R18") return BLUE;
        return GREY;
    case 4:
        if (key == "TV-Y" || key == "TV-G") return GREEN;
        return GREY;
    case 5:
        if (key == "TV-PG" || key == "TV-Y7") return YELLOW;
        if (key == "PG-13" || key == "TV-14") return ORANGE;
        if (key == "TV-MA") return RED;
        if (key == "NC-17") return DARK_RED;
        return GREY;
    case 8:
        if (key == "TV-Y7-FV") return YELLOW;
        return GREY;
    default:
        return GREY;
    }
}

Pair ofTone(std::string_view tone, std::string_view label) {
    if (tone == "green") {
        return GREEN;
    }
    if (tone == "yellow") {
        return YELLOW;
    }
    if (tone == "orange") {
        return ORANGE;
    }
    if (tone == "pink") {
        return PINK;
    }
    if (tone == "red") {
        return RED;
    }
    if (tone == "dark_red") {
        return DARK_RED;
    }
    if (tone == "blue") {
        return BLUE;
    }
    if (tone == "grey") {
        return GREY;
    }
    return ofLabel(label);
}

} // namespace AgeInk

namespace Rtl {

void rowPlacesInto(int count, int at, bool rtl, bool ranked, bool row_focused,
                   std::vector<TilePlace> &out) {
    out.clear();
    if (count <= 0) {
        return;
    }
    if (out.capacity() < 8) {
        out.reserve(8);
    }
    const int focus = std::min(std::max(at, 0), count - 1);
    const int lead = ranked ? Top10::LEAD : Row::CARD_X;
    const int ahead_start = ranked ? Top10::AHEAD_X : Row::AHEAD_X;
    const int step = ranked ? Top10::STEP : Row::STEP;

    if (focus > 0) {
        const int behind_x = ranked ? (lead - Top10::STEP) : Row::BEHIND_X;
        TilePlace behind;
        behind.index = focus - 1;
        behind.x = across(behind_x, Row::TILE_WIDE, rtl);
        behind.y = Row::POSTER_Y;
        behind.wide = Row::TILE_WIDE;
        behind.high = Row::TILE_HIGH;
        behind.open = false;
        behind.outline = false;
        behind.alpha_share = Row::BEHIND_SHARE;
        if (ranked) {
            behind.rank = focus;
            behind.rank_x = across(behind_x - Top10::GUTTER, Top10::RANK_WIDE, rtl);
        }
        out.push_back(behind);
    }

    {
        TilePlace open;
        open.index = focus;
        open.x = across(lead, Row::CARD_WIDE, rtl);
        open.y = Row::CARD_Y;
        open.wide = Row::CARD_WIDE;
        open.high = Row::CARD_HIGH;
        open.open = true;
        open.outline = row_focused;
        open.alpha_share = 100;
        if (ranked) {
            open.rank = focus + 1;
            open.rank_x = across(lead - Top10::GUTTER, Top10::RANK_WIDE, rtl);
        }
        out.push_back(open);
    }

    for (int i = focus + 1; i < count; ++i) {
        const int x_ltr = ahead_start + (i - focus - 1) * step;
        if (x_ltr >= Ref::W) {
            break;
        }
        TilePlace tile;
        tile.index = i;
        tile.x = across(x_ltr, Row::TILE_WIDE, rtl);
        tile.y = Row::POSTER_Y;
        tile.wide = Row::TILE_WIDE;
        tile.high = Row::TILE_HIGH;
        tile.open = false;
        tile.outline = false;
        tile.alpha_share = 100;
        if (ranked) {
            tile.rank = i + 1;
            tile.rank_x = across(x_ltr - Top10::GUTTER, Top10::RANK_WIDE, rtl);
        }
        out.push_back(tile);
    }
}

std::vector<TilePlace> rowPlaces(int count, int at, bool rtl, bool ranked, bool row_focused) {
    std::vector<TilePlace> out;
    rowPlacesInto(count, at, rtl, ranked, row_focused, out);
    return out;
}

void nextRowPlacesInto(int count, int at, bool rtl, bool ranked, int top_y,
                       std::vector<TilePlace> &out) {
    out.clear();
    if (count <= 0) {
        return;
    }
    if (out.capacity() < 8) {
        out.reserve(8);
    }
    const int start = std::min(std::max(at, 0), count - 1);
    const int lead = ranked ? Top10::LEAD : Row::CARD_X;
    const int step = ranked ? Top10::STEP : Row::STEP;
    for (int i = start; i < count; ++i) {
        const int x_ltr = lead + (i - start) * step;
        if (x_ltr >= Ref::W) {
            break;
        }
        TilePlace tile;
        tile.index = i;
        tile.x = across(x_ltr, Row::TILE_WIDE, rtl);
        tile.y = top_y;
        tile.wide = Row::TILE_WIDE;
        tile.high = Row::TILE_HIGH;
        tile.open = false;
        tile.outline = false;
        tile.alpha_share = Row::NEXT_ROW_SHARE;
        if (ranked) {
            tile.rank = i + 1;
            tile.rank_x = across(x_ltr - Top10::GUTTER, Top10::RANK_WIDE, rtl);
        }
        out.push_back(tile);
    }
}

std::vector<TilePlace> nextRowPlaces(int count, int at, bool rtl, bool ranked, int top_y) {
    std::vector<TilePlace> out;
    nextRowPlacesInto(count, at, rtl, ranked, top_y, out);
    return out;
}

} // namespace Rtl

} // namespace streams::paint
