#include "scene.h"

#include <algorithm>
#include <array>

namespace streams::scene {

std::string_view word(const Context &ctx, std::string_view key) {
    if (ctx.words == nullptr || key.empty()) return {};
    struct KeyBuf {
        std::string s;
        KeyBuf() { s.reserve(128); }
    };
    thread_local KeyBuf key_buf;
    key_buf.s.assign(key.data(), key.size());
    auto found = ctx.words->find(key_buf.s);
    if (found == ctx.words->end()) return {};
    return found->second;
}

float measureTextWidth(std::string_view utf8, float font_size, Weight weight) {
    if (utf8.empty() || font_size <= 0.0f) return 0.0f;
    // Calibrated as a tight upper bound against bundled `Inter` (`apps/xbox/assets/inter.ttf`)
    // across all 18 languages in `strings/*.json` so pills sized to their words never truncate.
    float weight_scale = 1.04f;
    switch (weight) {
    case Weight::Normal: weight_scale = 1.04f; break;
    case Weight::Medium: weight_scale = 1.07f; break;
    case Weight::Bold: weight_scale = 1.12f; break;
    case Weight::ExtraBold: weight_scale = 1.16f; break;
    }

    float units = 0.0f;
    std::size_t i = 0;
    while (i < utf8.size()) {
        unsigned char c = static_cast<unsigned char>(utf8[i]);
        if (c < 0x80) {
            if (c == ' ') {
                units += 0.29f;
            } else if (c == 'i' || c == 'l' || c == 'I' || c == '.' || c == ',' || c == ':' ||
                       c == ';' || c == '!' || c == '\'' || c == '|') {
                units += 0.28f;
            } else if (c == 'f' || c == 'j' || c == 'r' || c == 't' || c == '-' || c == '(' ||
                       c == ')') {
                units += 0.39f;
            } else if (c == 'm' || c == 'w' || c == 'M' || c == 'W' || c == '@') {
                units += 0.88f;
            } else if (c >= '0' && c <= '9') {
                units += 0.65f;
            } else if (c == '+') {
                units += 0.64f;
            } else if (c >= 'A' && c <= 'Z') {
                units += 0.72f;
            } else {
                units += 0.58f;
            }
            ++i;
        } else {
            // Decode UTF-8 sequence length so CJK/Arabic/Cyrillic/accented codepoints advance properly.
            std::size_t seq = 1;
            std::uint32_t cp = c;
            if ((c & 0xE0) == 0xC0 && i + 1 < utf8.size()) {
                seq = 2;
                cp = ((c & 0x1Fu) << 6) | (static_cast<unsigned char>(utf8[i + 1]) & 0x3Fu);
            } else if ((c & 0xF0) == 0xE0 && i + 2 < utf8.size()) {
                seq = 3;
                cp = ((c & 0x0Fu) << 12) |
                     ((static_cast<unsigned char>(utf8[i + 1]) & 0x3Fu) << 6) |
                     (static_cast<unsigned char>(utf8[i + 2]) & 0x3Fu);
            } else if ((c & 0xF8) == 0xF0 && i + 3 < utf8.size()) {
                seq = 4;
                cp = ((c & 0x07u) << 18) |
                     ((static_cast<unsigned char>(utf8[i + 1]) & 0x3Fu) << 12) |
                     ((static_cast<unsigned char>(utf8[i + 2]) & 0x3Fu) << 6) |
                     (static_cast<unsigned char>(utf8[i + 3]) & 0x3Fu);
            }
            // Wide CJK / Hangul ideographs and horizontal ellipsis vs Latin/Arabic/Cyrillic.
            if ((cp >= 0x3000 && cp <= 0x9FFF) || (cp >= 0xAC00 && cp <= 0xD7AF) ||
                (cp >= 0xFF00 && cp <= 0xFFEF) || cp == 0x2026) {
                units += 1.02f;
            } else {
                units += 0.66f;
            }
            i += seq;
        }
    }
    return units * font_size * weight_scale;
}

Frame::Frame() {
    reserve(256, 64, 4096);
    tile_scratch_.reserve(32);
}

void Frame::reset() {
    commands_.clear();
    stops_.clear();
    strings_.clear();
    tile_scratch_.clear();
}

void Frame::reserve(std::size_t commands, std::size_t stops, std::size_t string_bytes) {
    commands_.reserve(commands);
    stops_.reserve(stops);
    strings_.reserve(string_bytes);
}

Span Frame::intern(std::string_view s) {
    if (s.empty()) return {0, 0};
    std::uint32_t off = static_cast<std::uint32_t>(strings_.size());
    strings_.insert(strings_.end(), s.begin(), s.end());
    return {off, static_cast<std::uint32_t>(s.size())};
}

std::string_view Frame::view(Span s) const {
    if (s.length == 0 || static_cast<std::size_t>(s.offset) + s.length > strings_.size()) {
        return {};
    }
    return std::string_view(strings_.data() + s.offset, s.length);
}

Span Frame::internInt(std::int64_t value) {
    std::array<char, 32> buf{};
    std::size_t pos = buf.size();
    bool neg = value < 0;
    std::uint64_t u = neg ? (0ULL - static_cast<std::uint64_t>(value))
                          : static_cast<std::uint64_t>(value);
    if (u == 0) {
        buf[--pos] = '0';
    } else {
        while (u > 0) {
            buf[--pos] = static_cast<char>('0' + (u % 10));
            u /= 10;
        }
    }
    if (neg) buf[--pos] = '-';
    return intern(std::string_view(buf.data() + pos, buf.size() - pos));
}

Span Frame::internJoin(std::string_view a, std::string_view b) {
    if (a.empty() && b.empty()) return {0, 0};
    std::uint32_t off = static_cast<std::uint32_t>(strings_.size());
    strings_.insert(strings_.end(), a.begin(), a.end());
    strings_.insert(strings_.end(), b.begin(), b.end());
    return {off, static_cast<std::uint32_t>(a.size() + b.size())};
}

Span Frame::internJoin3(std::string_view a, std::string_view b, std::string_view c) {
    if (a.empty() && b.empty() && c.empty()) return {0, 0};
    std::uint32_t off = static_cast<std::uint32_t>(strings_.size());
    strings_.insert(strings_.end(), a.begin(), a.end());
    strings_.insert(strings_.end(), b.begin(), b.end());
    strings_.insert(strings_.end(), c.begin(), c.end());
    return {off, static_cast<std::uint32_t>(a.size() + b.size() + c.size())};
}

Span Frame::internFill(std::string_view pattern, std::string_view hole, std::string_view value) {
    std::size_t pos = pattern.find(hole);
    if (pos == std::string_view::npos) return intern(pattern);
    return internJoin3(pattern.substr(0, pos), value, pattern.substr(pos + hole.size()));
}

void Frame::fillRect(Rect r, float radius, std::uint32_t color, Role role, std::int32_t index,
                     bool focused) {
    if (r.empty() || (color >> 24) == 0) return;
    Command c{};
    c.kind = Kind::FillRect;
    c.role = role;
    c.index = index;
    c.focused = focused;
    c.rect = r;
    c.radius = radius;
    c.color = color;
    commands_.push_back(c);
}

void Frame::strokeRect(Rect r, float radius, std::uint32_t color, float stroke_width, Role role,
                       std::int32_t index, bool focused) {
    if (r.empty() || stroke_width <= 0.0f || (color >> 24) == 0) return;
    Command c{};
    c.kind = Kind::StrokeRect;
    c.role = role;
    c.index = index;
    c.focused = focused;
    c.rect = r;
    c.radius = radius;
    c.color = color;
    c.stroke_width = stroke_width;
    commands_.push_back(c);
}

void Frame::linearGradient(Rect r, float radius, float x0, float y0, float x1, float y1,
                           const GradientStop *stops, std::size_t count, Role role) {
    if (r.empty() || stops == nullptr || count == 0) return;
    std::uint32_t off = static_cast<std::uint32_t>(stops_.size());
    stops_.insert(stops_.end(), stops, stops + count);
    Command c{};
    c.kind = Kind::LinearGradient;
    c.role = role;
    c.rect = r;
    c.radius = radius;
    c.x0 = x0;
    c.y0 = y0;
    c.x1 = x1;
    c.y1 = y1;
    c.stop_offset = off;
    c.stop_count = static_cast<std::uint32_t>(count);
    commands_.push_back(c);
}

void Frame::linearGradient(Rect r, float radius, float x0, float y0, float x1, float y1,
                           std::initializer_list<GradientStop> stops, Role role) {
    linearGradient(r, radius, x0, y0, x1, y1, stops.begin(), stops.size(), role);
}

void Frame::picture(Rect r, std::string_view url, Crop crop, float radius, float opacity,
                    std::uint32_t fallback, Role role, std::int32_t index, bool focused) {
    pictureSpan(r, intern(url), crop, radius, opacity, fallback, role, index, focused);
}

void Frame::pictureSpan(Rect r, Span url, Crop crop, float radius, float opacity,
                        std::uint32_t fallback, Role role, std::int32_t index, bool focused) {
    if (r.empty() || opacity <= 0.0f) return;
    Command c{};
    c.kind = Kind::Picture;
    c.role = role;
    c.index = index;
    c.focused = focused;
    c.rect = r;
    c.radius = radius;
    c.span = url;
    c.crop = crop;
    c.opacity = opacity;
    c.secondary_color = fallback;
    commands_.push_back(c);
}

void Frame::text(Rect r, std::string_view utf8, float font_size, Weight weight, std::uint32_t color,
                 int max_lines, Align align, VAlign valign, bool ellipsis, bool rtl, Role role,
                 std::int32_t index, bool focused) {
    if (utf8.empty()) return;
    textSpan(r, intern(utf8), font_size, weight, color, max_lines, align, valign, ellipsis, rtl,
             role, index, focused);
}

void Frame::textSpan(Rect r, Span utf8, float font_size, Weight weight, std::uint32_t color,
                     int max_lines, Align align, VAlign valign, bool ellipsis, bool rtl, Role role,
                     std::int32_t index, bool focused) {
    if (r.empty() || utf8.empty() || font_size <= 0.0f || (color >> 24) == 0) return;
    Command c{};
    c.kind = Kind::Text;
    c.role = role;
    c.index = index;
    c.focused = focused;
    c.rect = r;
    c.span = utf8;
    c.font_size = font_size;
    c.weight = weight;
    c.color = color;
    c.max_lines = max_lines;
    c.align = align;
    c.valign = valign;
    c.ellipsis = ellipsis;
    c.rtl = rtl;
    commands_.push_back(c);
}

void Frame::icon(Rect r, IconId id, std::uint32_t color, bool flip_rtl, Role role,
                 std::int32_t index, bool focused) {
    if (r.empty() || id == IconId::None || (color >> 24) == 0) return;
    Command c{};
    c.kind = Kind::Icon;
    c.role = role;
    c.index = index;
    c.focused = focused;
    c.rect = r;
    c.icon = id;
    c.color = color;
    c.flip_rtl = flip_rtl;
    commands_.push_back(c);
}

void Frame::ticket(Rect r, std::string_view label, float font_size, std::uint32_t fill,
                   std::uint32_t ink, Role role) {
    if (r.empty() || label.empty()) return;
    Command c{};
    c.kind = Kind::Ticket;
    c.role = role;
    c.rect = r;
    c.span = intern(label);
    c.font_size = font_size;
    c.color = fill;
    c.secondary_color = ink;
    c.radius = 2.0f; // TicketPlate.CORNER
    commands_.push_back(c);
}

void Frame::pushClip(Rect r, float radius) {
    Command c{};
    c.kind = Kind::PushClip;
    c.rect = r;
    c.radius = radius;
    commands_.push_back(c);
}

void Frame::popClip() {
    Command c{};
    c.kind = Kind::PopClip;
    commands_.push_back(c);
}

void Frame::pushOpacity(float alpha) {
    Command c{};
    c.kind = Kind::PushOpacity;
    c.opacity = std::clamp(alpha, 0.0f, 1.0f);
    commands_.push_back(c);
}

void Frame::popOpacity() {
    Command c{};
    c.kind = Kind::PopOpacity;
    commands_.push_back(c);
}

bool clipsAndOpacityBalanced(const Frame &frame) {
    int clips = 0;
    int opacities = 0;
    for (const auto &c : frame.commands()) {
        if (c.kind == Kind::PushClip) {
            ++clips;
        } else if (c.kind == Kind::PopClip) {
            --clips;
            if (clips < 0) return false;
        } else if (c.kind == Kind::PushOpacity) {
            ++opacities;
        } else if (c.kind == Kind::PopOpacity) {
            --opacities;
            if (opacities < 0) return false;
        }
    }
    return clips == 0 && opacities == 0;
}

int countFocused(const Frame &frame, Role role) {
    int n = 0;
    for (const auto &c : frame.commands()) {
        if (c.focused && (role == Role::None || c.role == role)) {
            ++n;
        }
    }
    return n;
}

} // namespace streams::scene
