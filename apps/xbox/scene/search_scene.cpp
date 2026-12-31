#include "search_scene.h"

#include <algorithm>
#include <array>
#include <string>
#include <vector>

#include "parts.h"

namespace streams::scene {

namespace {

// Encodes one Unicode code point into a small stack buffer (zero heap allocation).
std::string_view encodeUtf8(std::uint32_t cp, char (&buf)[4]) {
    if (cp < 0x80) {
        buf[0] = static_cast<char>(cp);
        return std::string_view(buf, 1);
    }
    if (cp < 0x800) {
        buf[0] = static_cast<char>(0xC0 | (cp >> 6));
        buf[1] = static_cast<char>(0x80 | (cp & 0x3F));
        return std::string_view(buf, 2);
    }
    if (cp < 0x10000) {
        buf[0] = static_cast<char>(0xE0 | (cp >> 12));
        buf[1] = static_cast<char>(0x80 | ((cp >> 6) & 0x3F));
        buf[2] = static_cast<char>(0x80 | (cp & 0x3F));
        return std::string_view(buf, 3);
    }
    buf[0] = static_cast<char>(0xF0 | (cp >> 18));
    buf[1] = static_cast<char>(0x80 | ((cp >> 12) & 0x3F));
    buf[2] = static_cast<char>(0x80 | ((cp >> 6) & 0x3F));
    buf[3] = static_cast<char>(0x80 | (cp & 0x3F));
    return std::string_view(buf, 4);
}

void drawLetterGrid(Frame &frame, float logical_x, float logical_y,
                    const streams::search::LetterKeys &keys,
                    const streams::search::LetterPlace *focus, bool rtl) {
    using TopKey = streams::search::TopKey;
    constexpr float step = static_cast<float>(streams::search::StepPx); // 66
    constexpr float cell = static_cast<float>(streams::search::CellPx); // 62
    float key_r = static_cast<float>(paint::Corner::key());

    // Line 0: Space, 123, Globe?, Delete (`LetterGrid.kt:255-266`).
    auto parts = keys.parts();
    auto tops = keys.tops();
    for (std::size_t i = 0; i < parts.size() && i < tops.size(); ++i) {
        int span = parts[i].last - parts[i].first + 1;
        float cx = logical_x + static_cast<float>(parts[i].first) * step;
        float cw = static_cast<float>(span) * step - 4.0f;
        bool on = (focus != nullptr && focus->line == 0 && parts[i].contains(focus->column));
        Rect r = mirrorX({cx, logical_y, cw, cell}, rtl);
        std::uint32_t bg = on ? kWhite : paint::Ink::white(10);
        std::uint32_t fg = on ? paint::Ink::BACK : paint::Ink::white(75);
        frame.fillRect(r, key_r, bg, Role::KeyCap, static_cast<std::int32_t>(i), on);

        if (tops[i] == TopKey::Digits) {
            frame.text(r, keys.switch_word, 26.0f, Weight::Normal, fg, 1, Align::Center,
                       VAlign::Center, true, false);
        } else {
            IconId ic = IconId::Space;
            if (tops[i] == TopKey::Globe) ic = IconId::Globe;
            else if (tops[i] == TopKey::Delete) ic = IconId::Erase;
            constexpr float isz = 34.0f;
            frame.icon({r.x + (cw - isz) * 0.5f, r.y + (cell - isz) * 0.5f, isz, isz}, ic, fg,
                       false, Role::Icon, static_cast<std::int32_t>(i));
        }
    }

    // Letter rows 1..lines-1 (`LetterGrid.kt:267-274`).
    int num_lines = keys.lines();
    for (int line = 1; line < num_lines; ++line) {
        for (int col = 0; col < streams::search::Across; ++col) {
            auto cp = keys.at(line, col);
            if (!cp.has_value()) continue;
            bool on = (focus != nullptr && focus->line == line && focus->column == col);
            float cx = logical_x + static_cast<float>(col) * step;
            float cy = logical_y + static_cast<float>(line) * step;
            Rect r = mirrorX({cx, cy, cell, cell}, rtl);
            std::uint32_t bg = on ? kWhite : paint::Ink::white(10);
            std::uint32_t fg = on ? paint::Ink::BACK : paint::Ink::white(75);
            int idx = line * 16 + col;
            frame.fillRect(r, key_r, bg, Role::KeyCap, idx, on);

            char utf8_buf[4];
            std::string_view glyph = encodeUtf8(*cp, utf8_buf);
            frame.text(r, glyph, 30.0f, Weight::Normal, fg, 1, Align::Center, VAlign::Center,
                       false, false);
        }
    }
}

} // namespace

void buildSearchScene(Frame &frame, const SearchSceneView &view, const Context &ctx) {
    using Zone = streams::search::Zone;
    using Feed = streams::place::Feed;

    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);
    if (view.search == nullptr) return;
    const auto &s = *view.search;

    // 1. Results / Recommendations 4-across poster grid (`Search.kt:381-399`).
    bool show_sugg = s.showSuggestions();
    const auto &shown = s.shown();
    if (!shown.empty()) {
        drawPosterGrid(frame, shown, s.zone() == Zone::Results ? s.result() : -1,
                       static_cast<float>(paint::Grid::LEFT), show_sugg ? 288.0f : 232.0f, ctx);
    } else if (s.loadState() == streams::search::LoadState::Empty && ctx.words != nullptr) {
        std::string empty_msg = s.emptyMessage(*ctx.words);
        frame.text(mirrorX({static_cast<float>(paint::Grid::LEFT), show_sugg ? 304.0f : 248.0f,
                            1200.0f, 96.0f},
                           ctx.rtl),
                   empty_msg, 30.0f, Weight::Normal, paint::Ink::MUTED, 2, Align::Start,
                   VAlign::Top, true, ctx.rtl, Role::Body);
    }

    // 2. TopBar (`Search.kt:400`).
    {
        Feed bar_feed;
        bar_feed.tabs = s.tabs();
        bar_feed.active = Feed::SEARCH_TAB;
        bar_feed.has_bell = s.hasBell();
        bar_feed.unread = s.unread();
        bar_feed.server = std::string(ctx.server);
        if (view.who != nullptr) {
            bar_feed.has_who = true;
            bar_feed.who = *view.who;
        } else if (s.hasWho()) {
            bar_feed.has_who = true;
            bar_feed.who.name = "P";
        }
        drawTopBar(frame, bar_feed, s.zone() == Zone::Top ? s.tab() : -1, ctx);
    }

    // 3. 7-across LetterGrid at (PAGE_EDGE = 72, 160) (`Search.kt:401`).
    streams::settings::Words empty_words;
    const auto &words_ref = ctx.words ? *ctx.words : empty_words;
    auto keys = s.letterKeys(words_ref, ctx.rtl);
    const streams::search::LetterPlace *grid_focus =
        (s.zone() == Zone::Letters) ? &s.place() : nullptr;
    drawLetterGrid(frame, static_cast<float>(paint::Corner::PAGE_EDGE), 160.0f, keys, grid_focus,
                   ctx.rtl);

    // 4. Genres menu below LetterGrid (`Search.kt:402-408`).
    if (!s.genres().empty()) {
        std::array<MenuItem, 8> g_items{};
        std::size_t gn = std::min(s.genres().size(), g_items.size());
        for (std::size_t i = 0; i < gn; ++i) {
            g_items[i] = {s.genres()[i].label, IconId::None};
        }
        float gy = 160.0f + static_cast<float>(keys.highPx()) + 14.0f;
        drawMenu(frame, static_cast<float>(paint::Corner::PAGE_EDGE - 36), gy, 440.0f,
                 g_items.data(), gn, s.zone() == Zone::Genres ? s.genre() : -1, -1, ctx.rtl);
    }

    // 5. Query / Recommended heading at (566, 150) (`Search.kt:409-436`).
    constexpr float right_x = static_cast<float>(paint::Grid::LEFT);
    if (!s.text().empty()) {
        Rect ic_r = mirrorX({right_x, 156.0f, 34.0f, 34.0f}, ctx.rtl);
        frame.icon(ic_r, IconId::Search, paint::Ink::white(85), false, Role::Icon);
        frame.text(mirrorX({right_x + 50.0f, 150.0f, 1230.0f, 52.0f}, ctx.rtl), s.text(), 40.0f,
                   Weight::Normal, kWhite, 1, Align::Start, VAlign::Top, true, ctx.rtl,
                   Role::Heading);
    } else {
        std::string head = s.heading(words_ref);
        frame.text(mirrorX({right_x, 150.0f, 1280.0f, 52.0f}, ctx.rtl), head, 40.0f, Weight::Normal,
                   kWhite, 1, Align::Start, VAlign::Top, true, ctx.rtl, Role::Heading);
    }

    // 6. Type-ahead suggestion pills at (566, 212, w=1280) (`Search.kt:437-477`).
    if (show_sugg) {
        Rect clip_r = mirrorX({right_x, 212.0f, 1280.0f, 54.0f}, ctx.rtl);
        frame.pushClip(clip_r, 0.0f);

        const auto &suggs = s.suggestions();
        float cursor = right_x;
        for (int i = 0; i < static_cast<int>(suggs.size()); ++i) {
            const auto &item = suggs[static_cast<std::size_t>(i)];
            float cw = measureTextWidth(item, 26.0f, Weight::Medium) + 48.0f;
            Rect pill = mirrorX({cursor, 212.0f, cw, 54.0f}, ctx.rtl);
            if (cursor > right_x + 1280.0f) break; // Off-screen suggestion chips culled.
            bool on = (s.zone() == Zone::Suggestions && i == s.suggestion());
            frame.fillRect(pill, 27.0f, on ? kWhite : paint::Ink::white(16), Role::Pill, i, on);
            frame.text(pill, item, 26.0f, Weight::Medium, on ? paint::Ink::BACK : kWhite, 1,
                       Align::Center, VAlign::Center, true, ctx.rtl);
            cursor += cw + 12.0f;
        }
        frame.popClip();
    }
}

} // namespace streams::scene
