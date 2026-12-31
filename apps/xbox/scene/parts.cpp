#include "parts.h"

#include <algorithm>
#include <array>
#include <cmath>

namespace streams::scene {

namespace {

// Extracts the first UTF-8 character and uppercases ASCII a-z (for Face monogram fallback).
std::string_view firstUpperChar(std::string_view name, char (&scratch)[8]) {
    if (name.empty()) return {};
    unsigned char c = static_cast<unsigned char>(name[0]);
    if (c < 0x80) {
        scratch[0] = (c >= 'a' && c <= 'z') ? static_cast<char>(c - ('a' - 'A'))
                                            : static_cast<char>(c);
        return std::string_view(scratch, 1);
    }
    std::size_t len = 1;
    if ((c & 0xE0) == 0xC0) len = 2;
    else if ((c & 0xF0) == 0xE0) len = 3;
    else if ((c & 0xF8) == 0xF0) len = 4;
    len = std::min(len, name.size());
    for (std::size_t i = 0; i < len; ++i) scratch[i] = name[i];
    return std::string_view(scratch, len);
}

enum class BadgeDigits : std::uint8_t { Latn, Arab, ArabExt };

BadgeDigits badgeDigitsFor(const Context &ctx) {
    std::string_view digits = word(ctx, "language.digits");
    if (digits == "arab") return BadgeDigits::Arab;
    if (digits == "arabext") return BadgeDigits::ArabExt;
    if (digits == "latn") return BadgeDigits::Latn;
    std::string_view lang = ctx.language;
    const std::size_t sep = lang.find_first_of("-_");
    if (sep != std::string_view::npos) lang = lang.substr(0, sep);
    if (lang.size() == 2) {
        const char a = (lang[0] >= 'A' && lang[0] <= 'Z') ? static_cast<char>(lang[0] + 32) : lang[0];
        const char b = (lang[1] >= 'A' && lang[1] <= 'Z') ? static_cast<char>(lang[1] + 32) : lang[1];
        if (a == 'a' && b == 'r') return BadgeDigits::Arab;
        if (a == 'f' && b == 'a') return BadgeDigits::ArabExt;
    }
    return BadgeDigits::Latn;
}

std::string_view formatRankDigits(std::int64_t rank, BadgeDigits set, char (&buf)[48]) {
    std::size_t p = sizeof(buf);
    bool neg = rank < 0;
    std::uint64_t u = neg ? (0ULL - static_cast<std::uint64_t>(rank))
                          : static_cast<std::uint64_t>(rank);
    auto pushDigit = [&](int d) {
        if (set == BadgeDigits::Arab) {
            // Arabic-Indic U+0660..U+0669 -> UTF-8 D9 A0..A9.
            buf[--p] = static_cast<char>(0xA0 + d);
            buf[--p] = static_cast<char>(0xD9);
        } else if (set == BadgeDigits::ArabExt) {
            // Extended Arabic-Indic U+06F0..U+06F9 -> UTF-8 DB B0..B9.
            buf[--p] = static_cast<char>(0xB0 + d);
            buf[--p] = static_cast<char>(0xDB);
        } else {
            buf[--p] = static_cast<char>('0' + d);
        }
    };
    if (u == 0) {
        pushDigit(0);
    } else {
        while (u > 0) {
            pushDigit(static_cast<int>(u % 10));
            u /= 10;
        }
    }
    if (neg) buf[--p] = '-';
    return std::string_view(buf + p, sizeof(buf) - p);
}

// Formats badge text directly into Frame's string arena with zero heap allocation.
Span formatBadge(Frame &frame, const streams::place::Feed::Card::Mark &b, const Context &ctx) {
    if (b.kind == "new") {
        return frame.intern(word(ctx, "badge.new"));
    }
    if (b.kind == "ranked" && b.has_rank) {
        char digits[48]{};
        std::string_view num = formatRankDigits(b.rank, badgeDigitsFor(ctx), digits);
        std::string_view pat = word(ctx, "badge.ranked");
        if (pat.empty()) {
            return frame.internJoin("#", num);
        }
        constexpr std::string_view hole = "{rank}";
        std::size_t pos = pat.find(hole);
        if (pos == std::string_view::npos) return frame.intern(pat);
        return frame.internJoin3(pat.substr(0, pos), num, pat.substr(pos + hole.size()));
    }
    return {};
}

} // namespace

float measurePillWidth(std::string_view label, IconId icon) {
    if (label.empty() && icon == IconId::None) return 0.0f;
    float inner = measureTextWidth(label, kPillType, Weight::Bold);
    if (icon != IconId::None) {
        inner += kPillIcon + (label.empty() ? 0.0f : kPillIconGap);
    }
    return kPillPadX * 2.0f + inner;
}

float drawPill(Frame &frame, float x, float y, std::string_view label, bool focused, IconId icon,
               bool rtl, Role role, std::int32_t index) {
    if (label.empty() && icon == IconId::None) return 0.0f;
    float w = measurePillWidth(label, icon);
    Rect box = mirrorX({x, y, w, kPillHeight}, rtl);
    std::uint32_t bg = focused ? kWhite : paint::Ink::white(16);
    std::uint32_t fg = focused ? paint::Ink::BACK : kWhite;

    frame.fillRect(box, kPillHeight * 0.5f, bg, role, index, focused);

    if (icon != IconId::None) {
        Rect icon_r{x + kPillPadX, y + (kPillHeight - kPillIcon) * 0.5f, kPillIcon, kPillIcon};
        frame.icon(mirrorX(icon_r, rtl), icon, fg, false, Role::Icon, index, false);
        if (!label.empty()) {
            float tx = x + kPillPadX + kPillIcon + kPillIconGap;
            float tw = w - kPillPadX * 2.0f - kPillIcon - kPillIconGap;
            frame.text(mirrorX({tx, y, tw, kPillHeight}, rtl), label, kPillType, Weight::Bold, fg,
                       1, Align::Start, VAlign::Center, false, rtl, Role::None, index, false);
        }
    } else {
        frame.text(box, label, kPillType, Weight::Bold, fg, 1, Align::Center, VAlign::Center, false,
                   rtl, Role::None, index, false);
    }
    return w;
}

void drawPageHead(Frame &frame, std::string_view title, std::string_view help, bool rtl) {
    constexpr float x = static_cast<float>(paint::Corner::SUB_EDGE);
    constexpr float w = static_cast<float>(paint::Ref::W - paint::Corner::SUB_EDGE * 2);
    if (!title.empty()) {
        frame.text(mirrorX({x, 74.0f, w, 58.0f}, rtl), title, 44.0f, Weight::Bold, kWhite, 1,
                   Align::Start, VAlign::Top, true, rtl, Role::Heading);
    }
    if (!help.empty()) {
        frame.text(mirrorX({x, 148.0f, w, 42.0f}, rtl), help, 30.0f, Weight::Normal, kWhite, 1,
                   Align::Start, VAlign::Top, true, rtl, Role::Body);
    }
}

void drawFace(Frame &frame, Rect logical_rect, std::string_view picture, std::string_view name,
              bool kids, float radius, bool focused, bool rtl, Role role, std::int32_t index) {
    Rect r = mirrorX(logical_rect, rtl);
    std::uint32_t plate = kids ? paint::Ink::JOIN : paint::Ink::ACCENT;
    frame.fillRect(r, radius, plate, role, index, focused);

    char monogram_buf[8] = {};
    std::string_view initial = firstUpperChar(name, monogram_buf);
    if (!initial.empty()) {
        float font_sz = std::round(logical_rect.h * 0.46f);
        frame.text(r, initial, font_sz, Weight::ExtraBold, kWhite, 1, Align::Center, VAlign::Center,
                   false, false, Role::None, index, false);
    }

    if (!picture.empty()) {
        frame.picture(r, picture, Crop::Cover, radius, 1.0f, plate, Role::None, index, false);
    }

    if (focused) {
        frame.strokeRect(r, radius, kWhite, static_cast<float>(paint::Row::OUTLINE),
                         Role::FocusRing, index, true);
    }
}

void drawKeyboard(Frame &frame, float logical_x, float logical_y, const streams::keys::Keys &keys,
                  std::string_view cancel_label, std::string_view done_label, bool active,
                  bool rtl) {
    Rect panel = mirrorX({logical_x, logical_y, static_cast<float>(paint::Key::PANEL_W),
                          static_cast<float>(paint::Key::PANEL_H)},
                         rtl);
    float panel_radius = static_cast<float>(paint::Corner::panel());
    frame.fillRect(panel, panel_radius, paint::Ink::white(8), Role::Dialog);
    frame.strokeRect(panel, panel_radius, paint::Ink::white(25), 1.0f, Role::None);

    float origin_x = panel.x + static_cast<float>(paint::Key::INSET_X);
    float origin_y = panel.y + static_cast<float>(paint::Key::INSET_Y);
    auto rows = keys.caps();
    float key_radius = static_cast<float>(paint::Corner::key());

    for (int r = 0; r < static_cast<int>(rows.size()); ++r) {
        int lit = active ? keys.lit(r) : -1;
        const auto &line = rows[static_cast<std::size_t>(r)];
        for (int i = 0; i < static_cast<int>(line.size()); ++i) {
            const auto &cap = line[static_cast<std::size_t>(i)];
            bool on = (i == lit);
            bool is_pill =
                (cap.press == streams::keys::Press::Cancel || cap.press == streams::keys::Press::Done);

            float left = is_pill
                             ? (cap.press == streams::keys::Press::Cancel
                                    ? 0.0f
                                    : static_cast<float>(paint::Key::BUTTON_X))
                             : static_cast<float>(cap.column * paint::Key::STEP);
            float top = is_pill ? static_cast<float>(paint::Key::BUTTON_TOP)
                                : static_cast<float>(r * paint::Key::STEP);
            float wide = is_pill ? static_cast<float>(paint::Key::BUTTON_W)
                                 : static_cast<float>(cap.span * paint::Key::STEP -
                                                      (paint::Key::STEP - paint::Key::SIDE));
            float high = is_pill ? static_cast<float>(paint::Key::BUTTON_H)
                                 : static_cast<float>(paint::Key::SIDE);
            float radius = is_pill ? high * 0.5f : key_radius;

            Rect cap_rect{origin_x + left, origin_y + top, wide, high};
            std::uint32_t bg = on ? kWhite : paint::Ink::white(16);
            std::uint32_t fg = on ? paint::Ink::BACK : kWhite;
            int flat_idx = r * 16 + i;

            frame.fillRect(cap_rect, radius, bg, Role::KeyCap, flat_idx, on);

            if (cap.mark != streams::keys::Mark::None) {
                IconId icon_id = IconId::None;
                if (cap.mark == streams::keys::Mark::Shift) icon_id = IconId::Shift;
                else if (cap.mark == streams::keys::Mark::Space) icon_id = IconId::Space;
                else if (cap.mark == streams::keys::Mark::Erase) icon_id = IconId::Erase;
                constexpr float isz = 34.0f;
                Rect ir{cap_rect.x + (wide - isz) * 0.5f, cap_rect.y + (high - isz) * 0.5f, isz,
                        isz};
                frame.icon(ir, icon_id, fg, false, Role::Icon, flat_idx, false);
            } else {
                std::string_view label = cap.word;
                if (cap.press == streams::keys::Press::Cancel) label = cancel_label;
                else if (cap.press == streams::keys::Press::Done) label = done_label;
                frame.text(cap_rect, label, 26.0f, is_pill ? Weight::Bold : Weight::Medium, fg, 1,
                           Align::Center, VAlign::Center, true, false, Role::None, flat_idx, false);
            }
        }
    }
}

void ageTicketColors(std::string_view label, std::string_view tone, std::uint32_t &fill,
                     std::uint32_t &ink) {
    auto pair = paint::AgeInk::ofTone(tone, label);
    fill = pair.fill;
    ink = pair.ink;
}

float measureAgeTicketWidth(std::string_view label, float font_size) {
    if (label.empty()) return 0.0f;
    // TicketPlate proportions (`AgeTicket.kt`): minWidth = 2.4 * em, horizontal padding = 0.85 * em.
    float text_w = measureTextWidth(label, font_size, Weight::ExtraBold);
    return std::max(font_size * 2.4f, text_w + font_size * 1.7f);
}

float drawAgeTicket(Frame &frame, float logical_x, float logical_y, std::string_view label,
                    std::string_view tone, float font_size, bool rtl) {
    if (label.empty()) return 0.0f;
    float w = measureAgeTicketWidth(label, font_size);
    float h = std::round(font_size * 1.7f);
    std::uint32_t fill = 0;
    std::uint32_t ink = 0;
    ageTicketColors(label, tone, fill, ink);
    frame.ticket(mirrorX({logical_x, logical_y, w, h}, rtl), label, font_size, fill, ink,
                 Role::AgeTicket);
    return w;
}

void drawBadges(Frame &frame, float logical_x, float logical_y,
                const std::vector<streams::place::Feed::Card::Mark> &badges, const Context &ctx) {
    if (badges.empty()) return;
    constexpr float gap = 8.0f;
    constexpr float pad_x = 12.0f;
    constexpr float pad_y = 4.0f;
    constexpr float type_sz = 22.0f;
    constexpr float chip_h = type_sz + pad_y * 2.0f + 4.0f; // 34px
    float chip_r = static_cast<float>(paint::Corner::chip());

    float cursor = logical_x;
    for (std::size_t i = 0; i < badges.size(); ++i) {
        Span label_span = formatBadge(frame, badges[i], ctx);
        std::string_view label = frame.view(label_span);
        if (label.empty()) continue;
        float w = measureTextWidth(label, type_sz, Weight::Bold) + pad_x * 2.0f;
        Rect r = mirrorX({cursor, logical_y, w, chip_h}, ctx.rtl);
        frame.fillRect(r, chip_r, paint::Ink::black(72), Role::Badge, static_cast<std::int32_t>(i));
        frame.textSpan(r, label_span, type_sz, Weight::Bold, kWhite, 1, Align::Center,
                       VAlign::Center, true, ctx.rtl, Role::None, static_cast<std::int32_t>(i));
        cursor += w + gap;
    }
}

void drawMenu(Frame &frame, float logical_x, float logical_y, float width, const MenuItem *items,
              std::size_t count, int focus, int kept, bool rtl) {
    if (items == nullptr || count == 0) return;
    bool has_icons = false;
    for (std::size_t i = 0; i < count; ++i) {
        if (items[i].icon != IconId::None) {
            has_icons = true;
            break;
        }
    }
    constexpr float row_h = 63.0f;
    constexpr float row_gap = 6.0f;
    constexpr float icon_x = 33.0f;
    constexpr float icon_sz = 34.0f;
    float words_at = has_icons ? 90.0f : 36.0f;

    for (std::size_t i = 0; i < count; ++i) {
        int idx = static_cast<int>(i);
        bool on = (idx == focus);
        bool is_kept = (!on && idx == kept);
        float y = logical_y + static_cast<float>(i) * (row_h + row_gap);
        Rect pill = mirrorX({logical_x, y, width, row_h}, rtl);

        if (on) {
            frame.fillRect(pill, row_h * 0.5f, kWhite, Role::MenuItem, idx, true);
        } else if (is_kept) {
            frame.fillRect(pill, row_h * 0.5f, paint::Ink::white(14), Role::MenuItem, idx, false);
        }

        std::uint32_t fg = on ? paint::Ink::BACK : kWhite;
        if (items[i].icon != IconId::None) {
            Rect ir{logical_x + icon_x, y + (row_h - icon_sz) * 0.5f, icon_sz, icon_sz};
            frame.icon(mirrorX(ir, rtl), items[i].icon, fg, false, Role::Icon, idx, false);
        }
        Rect tr{logical_x + words_at, y, width - words_at - 24.0f, row_h};
        frame.text(mirrorX(tr, rtl), items[i].label, 30.0f, on ? Weight::Bold : Weight::Normal, fg,
                   1, Align::Start, VAlign::Center, true, rtl,
                   on ? Role::None : Role::MenuItem, idx, false);
    }
}

void drawTopBar(Frame &frame, const streams::place::Feed &feed, int focus, const Context &ctx) {
    namespace TB = paint::TopBar;
    using Feed = streams::place::Feed;

    constexpr float bar_top = static_cast<float>(TB::MID - TB::HIGH / 2); // 36
    constexpr float face_top = static_cast<float>(TB::MID - TB::FACE / 2); // 44
    constexpr float glyph = 34.0f;
    constexpr float tab_type = 26.0f;

    // 1. Profile face + caret at PAGE_EDGE (72, 44).
    if (feed.has_who) {
        bool who_on = (focus == Feed::WHO_TAB);
        float face_r = faceCorner(static_cast<float>(TB::FACE));
        drawFace(frame,
                 {static_cast<float>(paint::Corner::PAGE_EDGE), face_top,
                  static_cast<float>(TB::FACE), static_cast<float>(TB::FACE)},
                 feed.who.picture, feed.who.name, feed.who.kids, face_r, who_on, ctx.rtl,
                 Role::TopBarItem, Feed::WHO_TAB);
        Rect caret{static_cast<float>(paint::Corner::PAGE_EDGE + TB::FACE + 8),
                   face_top + (TB::FACE - 22.0f) * 0.5f, 22.0f, 22.0f};
        frame.icon(mirrorX(caret, ctx.rtl), IconId::CaretDown, kWhite, false, Role::Icon,
                   Feed::WHO_TAB, false);
    }

    // 2. Search circle at SEARCH_X (539, 36), plus an icon-only `Y` controller button badge
    // immediately beside it ONLY while the last press came from a controller (no words, on our own
    // neutral colours, mirrored cleanly in RTL).
    {
        if (ctx.show_controller_hints) {
            constexpr float hint_sz = 38.0f;
            constexpr float hint_gap = 12.0f;
            Rect hint = mirrorX({static_cast<float>(TB::SEARCH_X) - hint_gap - hint_sz,
                                 bar_top + (static_cast<float>(TB::HIGH) - hint_sz) * 0.5f,
                                 hint_sz, hint_sz},
                                ctx.rtl);
            frame.fillRect(hint, hint_sz * 0.5f, paint::Ink::white(14), Role::Badge,
                           Feed::SEARCH_TAB, false);
            frame.strokeRect(hint, hint_sz * 0.5f, paint::Ink::white(48), 1.5f, Role::Badge,
                             Feed::SEARCH_TAB, false);
            frame.text(hint, "Y", 24.0f, Weight::Bold, paint::Ink::white(86), 1, Align::Center,
                       VAlign::Center, false, false, Role::Badge, Feed::SEARCH_TAB, false);
        }

        bool on = (focus == Feed::SEARCH_TAB);
        bool here = (feed.active == Feed::SEARCH_TAB);
        Rect circle = mirrorX({static_cast<float>(TB::SEARCH_X), bar_top,
                               static_cast<float>(TB::HIGH), static_cast<float>(TB::HIGH)},
                              ctx.rtl);
        std::uint32_t bg = on ? kWhite : (here ? paint::Ink::white(16) : 0u);
        if (bg != 0u) {
            frame.fillRect(circle, TB::HIGH * 0.5f, bg, Role::TopBarItem, Feed::SEARCH_TAB, on);
        }
        Rect glass{circle.x + (TB::HIGH - glyph) * 0.5f, circle.y + (TB::HIGH - glyph) * 0.5f,
                   glyph, glyph};
        frame.icon(glass, IconId::Search, on ? paint::Ink::BACK : kWhite, false,
                   on ? Role::Icon : Role::TopBarItem, Feed::SEARCH_TAB, false);
    }

    // Pre-compute unread badge width (pinned to the bell's trailing edge like `TopBar.swift:171`,
    // growing inward away from the brand mark so multi-digit counts never touch the mark or tabs).
    float bell_left_bound = static_cast<float>(TB::BELL_X);
    Span unread_span{};
    float unread_w = 0.0f;
    if (feed.has_bell && feed.unread > 0) {
        constexpr float count_h = static_cast<float>(TB::COUNT_HIGH); // 32
        unread_span = frame.internInt(feed.unread);
        unread_w = std::max(
            count_h, measureTextWidth(frame.view(unread_span), tab_type, Weight::ExtraBold) +
                         static_cast<float>(TB::TAB_GAP * 2));
        bell_left_bound = std::min(bell_left_bound,
                                   static_cast<float>(TB::BELL_X + TB::HIGH) - unread_w);
    }

    // 3. Tabs starting at TABS_X (609, 36), up to 6 tabs, shrinking padding if needed to stop before
    // the bell and any multi-digit unread badge (`BarView.java:244-261`).
    {
        int count = std::min(static_cast<int>(feed.tabs.size()), TB::TAB_LIMIT);
        float pad = count >= TB::TAB_LIMIT ? 22.0f : 32.0f;
        float tabs_right_limit = bell_left_bound - static_cast<float>(TB::TAB_GAP);
        float max_tabs_w = tabs_right_limit - static_cast<float>(TB::TABS_X);

        auto measure_total = [&](float p) {
            float total = 0.0f;
            for (int i = 0; i < count; ++i) {
                if (i > 0) total += static_cast<float>(TB::TAB_GAP);
                total += measureTextWidth(feed.tabs[static_cast<std::size_t>(i)].label, tab_type,
                                          Weight::Medium) +
                         p * 2.0f;
            }
            return total;
        };
        if (measure_total(pad) > max_tabs_w) {
            pad = 16.0f;
        }

        float cursor = static_cast<float>(TB::TABS_X);
        for (int i = 0; i < count; ++i) {
            const auto &tab = feed.tabs[static_cast<std::size_t>(i)];
            float tw = measureTextWidth(tab.label, tab_type, Weight::Medium) + pad * 2.0f;
            if (cursor + tw > tabs_right_limit) {
                tw = std::max(0.0f, tabs_right_limit - cursor);
            }
            if (tw <= 0.0f) break;

            bool on = (focus == i);
            bool here = (feed.active == i);
            Rect pill = mirrorX({cursor, bar_top, tw, static_cast<float>(TB::HIGH)}, ctx.rtl);
            std::uint32_t bg = on ? kWhite : (here ? paint::Ink::white(16) : 0u);
            if (bg != 0u) {
                frame.fillRect(pill, TB::HIGH * 0.5f, bg, Role::TopBarItem, i, on);
            }
            frame.text(pill, tab.label, tab_type, Weight::Medium, on ? paint::Ink::BACK : kWhite, 1,
                       Align::Center, VAlign::Center, true, ctx.rtl,
                       bg != 0u ? Role::None : Role::TopBarItem, i, false);
            cursor += tw + static_cast<float>(TB::TAB_GAP);
        }
    }

    // 4. Notifications bell at BELL_X (1712, 36) with accent unread count pill.
    if (feed.has_bell) {
        bool on = (focus == Feed::BELL_TAB);
        Rect circle = mirrorX({static_cast<float>(TB::BELL_X), bar_top,
                               static_cast<float>(TB::HIGH), static_cast<float>(TB::HIGH)},
                              ctx.rtl);
        if (on) {
            frame.fillRect(circle, TB::HIGH * 0.5f, kWhite, Role::TopBarItem, Feed::BELL_TAB, true);
        }
        Rect chime{circle.x + (TB::HIGH - glyph) * 0.5f, circle.y + (TB::HIGH - glyph) * 0.5f,
                   glyph, glyph};
        frame.icon(chime, IconId::Bell, on ? paint::Ink::BACK : kWhite, false,
                   on ? Role::Icon : Role::TopBarItem, Feed::BELL_TAB, false);

        if (feed.unread > 0) {
            constexpr float count_h = static_cast<float>(TB::COUNT_HIGH); // 32
            Rect badge = mirrorX(
                {static_cast<float>(TB::BELL_X + TB::HIGH) - unread_w, bar_top, unread_w, count_h},
                ctx.rtl);
            frame.fillRect(badge, count_h * 0.5f, paint::Ink::ACCENT, Role::Badge);
            frame.textSpan(badge, unread_span, tab_type, Weight::ExtraBold, kWhite, 1, Align::Center,
                           VAlign::Center, false, false);
        }
    }

    // 5. Brand mark at far end (`Ref::W - PAGE_EDGE - BAR_HIGH = 1784`).
    {
        float mark_x = static_cast<float>(TB::MARK_X);
        Rect mark_r =
            mirrorX({mark_x, bar_top, static_cast<float>(TB::HIGH), static_cast<float>(TB::HIGH)},
                    ctx.rtl);
        std::string_view srv = !ctx.server.empty() ? ctx.server : std::string_view(feed.server);
        if (!srv.empty()) {
            Span url = frame.internJoin(srv, "/mark.svg");
            frame.pictureSpan(mark_r, url, Crop::Contain, 0.0f, 1.0f, 0u, Role::BrandMark);
        } else if (!ctx.brand.empty()) {
            char buf[8] = {};
            std::string_view initial = firstUpperChar(ctx.brand, buf);
            frame.text(mark_r, initial, 42.0f, Weight::ExtraBold, paint::Ink::JOIN, 1,
                       Align::Center, VAlign::Center, false, false, Role::BrandMark);
        }
    }
}

void drawFacts(Frame &frame, float logical_x, float logical_y, float max_w,
               const std::string_view *facts, std::size_t count, std::string_view age_label,
               std::string_view age_tone, const Context &ctx) {
    constexpr float type_sz = 24.0f;
    constexpr float line_h = 34.0f;
    constexpr float dot_sz = 6.0f;
    constexpr float dot_pad = 14.0f;
    constexpr float age_type = 20.0f;
    constexpr float age_gap = 20.0f;

    float cursor = logical_x;
    float right_limit = logical_x + max_w;
    bool drew_any = false;

    for (std::size_t i = 0; i < count; ++i) {
        if (facts[i].empty()) continue;
        float w = measureTextWidth(facts[i], type_sz, Weight::Bold);
        float need = drew_any ? (dot_pad * 2.0f + dot_sz + w) : w;
        if (max_w > 0.0f && cursor + need > right_limit) break;

        if (drew_any) {
            cursor += dot_pad;
            Rect dot = mirrorX({cursor, logical_y + (line_h - dot_sz) * 0.5f, dot_sz, dot_sz},
                               ctx.rtl);
            frame.fillRect(dot, dot_sz * 0.5f, paint::Ink::MUTED);
            cursor += dot_sz + dot_pad;
        }
        Rect tr = mirrorX({cursor, logical_y, w + 4.0f, line_h}, ctx.rtl);
        frame.text(tr, facts[i], type_sz, Weight::Bold, kWhite, 1, Align::Start, VAlign::Center,
                   true, ctx.rtl, Role::Body);
        cursor += w;
        drew_any = true;
    }

    if (!age_label.empty()) {
        float ticket_w = measureAgeTicketWidth(age_label, age_type);
        float gap = drew_any ? age_gap : 0.0f;
        if (max_w > 0.0f && drew_any && cursor + gap + ticket_w > right_limit) {
            // Wrap ticket onto the next line inside narrow sidebars (`Facts.kt` FlowRow).
            drawAgeTicket(frame, logical_x, logical_y + line_h + 8.0f, age_label, age_tone,
                          age_type, ctx.rtl);
        } else {
            drawAgeTicket(frame, cursor + gap, logical_y, age_label, age_tone, age_type, ctx.rtl);
        }
    }
}

void drawTickGrid(Frame &frame, const std::vector<std::string_view> &labels, int ticked, int focus,
                  bool rtl) {
    constexpr int kLines = 8;
    constexpr float kColX[4] = {212.0f, 612.0f, 1015.0f, 1425.0f};
    constexpr float kFirstMiddle = 293.0f;
    constexpr float kLineStep = 75.0f;

    for (int i = 0; i < static_cast<int>(labels.size()); ++i) {
        int col = std::min(i / kLines, 3);
        int row = i % kLines;
        float x = kColX[col] - 90.0f;
        float y = kFirstMiddle + static_cast<float>(row) * kLineStep - 31.0f;
        bool on = (i == focus);
        std::uint32_t fg = on ? paint::Ink::BACK : kWhite;
        Rect pill = mirrorX({x, y, 390.0f, 63.0f}, rtl);
        if (on) {
            frame.fillRect(pill, 31.5f, kWhite, Role::MenuItem, i, true);
        }
        if (i == ticked) {
            Rect ir = mirrorX({x + 32.0f, y + (63.0f - 34.0f) * 0.5f, 34.0f, 34.0f}, rtl);
            frame.icon(ir, IconId::Check, fg, false, Role::Icon, i);
        }
        Rect tr = mirrorX({x + 90.0f, y, 276.0f, 63.0f}, rtl);
        frame.text(tr, labels[static_cast<std::size_t>(i)], 30.0f,
                   on ? Weight::Bold : Weight::Normal, fg, 1, Align::Start, VAlign::Center, true,
                   rtl, on ? Role::None : Role::MenuItem, i, false);
    }
}

void drawLowPill(Frame &frame, float logical_y, std::string_view label, bool focused, bool rtl,
                 std::int32_t index) {
    if (label.empty()) return;
    float w = std::max(224.0f, measureTextWidth(label, 30.0f, Weight::Bold) + 64.0f);
    Rect r = mirrorX({static_cast<float>(paint::Corner::SUB_EDGE), logical_y, w, 61.0f}, rtl);
    frame.fillRect(r, 30.5f, focused ? kWhite : paint::Ink::white(16), Role::Pill, index, focused);
    frame.text(r, label, 30.0f, Weight::Bold, focused ? paint::Ink::BACK : kWhite, 1, Align::Center,
               VAlign::Center, false, rtl);
}

void drawPosterGrid(Frame &frame, const std::vector<streams::place::Feed::Card> &tiles, int focus,
                    float logical_left, float top_y, const Context &ctx) {
    if (tiles.empty()) return;
    namespace G = paint::Grid;
    constexpr float step_x = static_cast<float>(G::WIDE + G::GAP_X);
    constexpr float step_y = static_cast<float>(G::HIGH + G::GAP_Y);
    float card_r = static_cast<float>(paint::Corner::card());

    int line = std::max(focus, 0) / G::ACROSS;
    float scroll_y = static_cast<float>(line) * step_y;

    frame.pushClip({0.0f, top_y, static_cast<float>(paint::Ref::W),
                    static_cast<float>(paint::Ref::H) - top_y},
                   0.0f);

    for (int i = 0; i < static_cast<int>(tiles.size()); ++i) {
        int row = i / G::ACROSS;
        if (row < line - 1 || row > line + 2) continue; // Off-screen rows culled.
        int col = i % G::ACROSS;
        float x = logical_left + static_cast<float>(col) * step_x;
        float y = top_y + static_cast<float>(row) * step_y - scroll_y;
        Rect r = mirrorX({x, y, static_cast<float>(G::WIDE), static_cast<float>(G::HIGH)}, ctx.rtl);
        if (!r.intersects(CanvasRect)) continue;

        const auto &tile = tiles[static_cast<std::size_t>(i)];
        bool on = (i == focus);
        frame.pushClip(r, card_r);
        frame.fillRect(r, card_r, paint::Ink::RAISED, Role::Tile, i, on);
        if (!tile.tall.empty()) {
            frame.picture(r, tile.tall, Crop::Cover, 0.0f, 1.0f, paint::Ink::RAISED, Role::None, i);
        } else {
            frame.text({r.x + 18.0f, r.bottom() - 100.0f, r.w - 36.0f, 84.0f}, tile.name, 26.0f,
                       Weight::Bold, paint::Ink::white(90), 3, Align::Start, VAlign::Bottom, true,
                       ctx.rtl, Role::None, i);
        }
        if (!tile.badges.empty()) {
            drawBadges(frame, x + 12.0f, y + static_cast<float>(G::HIGH) - 46.0f, tile.badges, ctx);
        }
        frame.popClip();

        if (on) {
            frame.strokeRect(r, card_r, kWhite, 4.0f, Role::FocusRing, i, true);
        }
    }

    frame.popClip();
}

} // namespace streams::scene
