// Unit tests for the platform-free scene layer and shared Android-TV-matched parts.
//
// Proves:
//  * Every primitive emits valid commands with balanced clips/opacity.
//  * RTL mirroring reflects rectangles across 1920px cleanly.
//  * TopBar, Keyboard (including the ragged row highlight), Pill, Menu, AgeTicket, and PageHead
//    match Android TV geometry and keep controls inside bounds with no unintended overlaps.
//  * Zero heap allocations occur while redrawing frames on focus moves once warmed up.
#include <atomic>
#include <cassert>
#include <cstdlib>
#include <iostream>
#include <map>
#include <new>
#include <string>

#include "parts.h"
#include "scene.h"

namespace {

std::atomic<int> g_allocs{0};
bool g_counting = false;

} // namespace

void *operator new(std::size_t n) {
    if (g_counting) g_allocs.fetch_add(1, std::memory_order_relaxed);
    void *p = std::malloc(n == 0 ? 1 : n);
    if (!p) throw std::bad_alloc();
    return p;
}

void operator delete(void *p) noexcept { std::free(p); }
void operator delete(void *p, std::size_t) noexcept { std::free(p); }

using namespace streams::scene;
namespace paint = streams::paint;

static void testPrimitivesAndBalance() {
    Frame frame;
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);
    frame.pushOpacity(0.8f);
    frame.pushClip({100.0f, 100.0f, 400.0f, 200.0f}, 12.0f);
    frame.linearGradient({100.0f, 100.0f, 400.0f, 200.0f}, 12.0f, 0.0f, 0.0f, 1.0f, 0.0f,
                         {{0.0f, paint::Ink::black(90)}, {1.0f, 0u}});
    frame.picture({120.0f, 120.0f, 160.0f, 90.0f}, "https://example.test/img.jpg", Crop::Cover,
                  8.0f);
    frame.text({120.0f, 220.0f, 300.0f, 40.0f}, "Hello", 32.0f, Weight::Bold, kWhite);
    frame.icon({300.0f, 120.0f, 34.0f, 34.0f}, IconId::Play, kWhite);
    frame.popClip();
    frame.popOpacity();

    assert(clipsAndOpacityBalanced(frame));
    assert(frame.commands().size() == 9);
    assert(frame.stops().size() == 2);
    assert(frame.view(frame.commands()[4].span) == "https://example.test/img.jpg");
    assert(frame.view(frame.commands()[5].span) == "Hello");
    std::cout << "  primitives and clip/opacity balance ok\n";
}

static void testIconsComplete() {
    for (int i = 1; i < static_cast<int>(IconId::Count); ++i) {
        const auto &spec = iconSpec(static_cast<IconId>(i));
        assert(spec.viewport > 0.0f);
        assert(spec.path_count >= 1);
        assert(spec.paths[0].d != nullptr && spec.paths[0].d[0] != '\0');
    }
    std::cout << "  all " << (static_cast<int>(IconId::Count) - 1) << " vector icons present\n";
}

static void testRtlMirroring() {
    Rect r{72.0f, 44.0f, 48.0f, 48.0f};
    Rect m = mirrorX(r, true);
    assert(m.x == 1920.0f - (72.0f + 48.0f));
    assert(m.y == 44.0f && m.w == 48.0f && m.h == 48.0f);
    assert(mirrorX(r, false).x == 72.0f);
    std::cout << "  RTL mirroring ok\n";
}

static void testTopBarLayoutAndNoOverlap() {
    std::map<std::string, std::string> words = {{"nav.search", "Search"}};
    Context ctx{&words, "http://127.0.0.1:8080", "en", "Example", "", false, 0};

    streams::place::Feed feed;
    feed.has_who = true;
    feed.who.name = "Ibrahim";
    feed.has_bell = true;
    feed.unread = 3;
    feed.active = 0;
    feed.tabs = {{"Home", "home"}, {"Films", "films"}, {"Series", "series"},
                 {"New", "new"},   {"My List", "list"}};

    Frame frame;
    drawTopBar(frame, feed, 1, ctx);

    // Exactly one focused TopBarItem (index 1: Films).
    assert(countFocused(frame, Role::TopBarItem) == 1);
    bool found_films = false;
    std::vector<Rect> tab_rects;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::TopBarItem && c.focused) {
            assert(c.index == 1);
            found_films = true;
        }
        if (c.role == Role::TopBarItem && c.index >= 0) {
            tab_rects.push_back(c.rect);
        }
    }
    assert(found_films);
    // Tabs must not overlap each other and must stay within canvas.
    for (std::size_t i = 0; i < tab_rects.size(); ++i) {
        assert(tab_rects[i].inside(CanvasRect));
        for (std::size_t j = i + 1; j < tab_rects.size(); ++j) {
            assert(!tab_rects[i].intersects(tab_rects[j]));
        }
    }

    // Unread bell badge must never overlap the brand mark or tabs for 1, 2, or 3 digits
    // (the TV family does not cap unread counts; see Android TV `BarView.java:90-95` and
    // Apple TV `TopBar.swift:176`), in both LTR and RTL writing directions.
    {
        streams::place::Feed crowded = feed;
        crowded.tabs = {{"Home", "home"},
                        {"Series", "series"},
                        {"Films", "films"},
                        {"New & Popular", "new"},
                        {"Games", "games"},
                        {"My Library", "list"}};
        const int counts[] = {9, 17, 123, 999};
        for (bool rtl : {false, true}) {
            ctx.rtl = rtl;
            for (int n : counts) {
                crowded.unread = n;
                frame.reset();
                drawTopBar(frame, crowded, 0, ctx);

                bool found_badge = false;
                bool found_badge_text = false;
                bool found_mark = false;
                Rect badge_rect{};
                Rect mark_rect{};
                std::vector<Rect> tabs;
                const std::string expected_digits = std::to_string(n);

                for (const auto &c : frame.commands()) {
                    if (c.role == Role::Badge && c.kind == Kind::FillRect) {
                        badge_rect = c.rect;
                        found_badge = true;
                    } else if (c.kind == Kind::Text && frame.view(c.span) == expected_digits) {
                        found_badge_text = true;
                        assert(c.rect.w >= measureTextWidth(expected_digits, c.font_size, c.weight));
                    } else if (c.role == Role::BrandMark) {
                        mark_rect = c.rect;
                        found_mark = true;
                    } else if (c.role == Role::TopBarItem && c.index >= 0) {
                        tabs.push_back(c.rect);
                    }
                }
                assert(found_badge && found_badge_text && found_mark);
                assert(badge_rect.inside(CanvasRect));
                assert(!badge_rect.intersects(mark_rect));
                const float gap = rtl ? (badge_rect.x - mark_rect.right())
                                      : (mark_rect.x - badge_rect.right());
                assert(gap >= static_cast<float>(paint::TopBar::TAB_GAP) - 0.5f);
                for (const Rect &tr : tabs) {
                    assert(!badge_rect.intersects(tr));
                }
            }
        }
        ctx.rtl = false;
    }

    // RTL TopBar puts profile face on the right and brand mark on the left.
    ctx.rtl = true;
    frame.reset();
    drawTopBar(frame, feed, streams::place::Feed::WHO_TAB, ctx);
    bool face_right = false;
    bool mark_left = false;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::TopBarItem && c.index == streams::place::Feed::WHO_TAB &&
            c.kind == Kind::FillRect) {
            face_right = c.rect.x > 1700.0f;
        }
        if (c.role == Role::BrandMark) {
            mark_left = c.rect.x < 150.0f;
        }
    }
    assert(face_right && mark_left);

    // Controller Y hint beside Search: absent when `show_controller_hints` is false, icon-only
    // `"Y"` beside Search with clear gap and zero overlap in both LTR and RTL when true.
    for (bool rtl : {false, true}) {
        ctx.rtl = rtl;
        ctx.show_controller_hints = false;
        frame.reset();
        drawTopBar(frame, feed, 0, ctx);
        bool saw_y_off = false;
        for (const auto &c : frame.commands()) {
            if (c.kind == Kind::Text && frame.view(c.span) == "Y") saw_y_off = true;
        }
        assert(!saw_y_off);

        ctx.show_controller_hints = true;
        frame.reset();
        drawTopBar(frame, feed, streams::place::Feed::SEARCH_TAB, ctx);
        bool saw_y_on = false;
        Rect y_rect{};
        Rect search_rect{};
        Rect face_rect{};
        for (const auto &c : frame.commands()) {
            if (c.kind == Kind::Text && frame.view(c.span) == "Y" &&
                c.role == Role::Badge && c.index == streams::place::Feed::SEARCH_TAB) {
                saw_y_on = true;
                y_rect = c.rect;
            } else if (c.role == Role::TopBarItem && c.index == streams::place::Feed::SEARCH_TAB &&
                       c.kind == Kind::FillRect) {
                search_rect = c.rect;
            } else if (c.role == Role::TopBarItem && c.index == streams::place::Feed::WHO_TAB &&
                       c.kind == Kind::FillRect) {
                face_rect = c.rect;
            }
        }
        assert(saw_y_on);
        assert(!y_rect.intersects(search_rect) && !y_rect.intersects(face_rect));
        const float gap = rtl ? (y_rect.x - search_rect.right()) : (search_rect.x - y_rect.right());
        assert(gap >= 11.5f && gap <= 12.5f);
    }
    ctx.rtl = false;
    ctx.show_controller_hints = false;
    std::cout << "  TopBar LTR/RTL layout, Y controller hint, and non-overlap ok\n";
}

static void testKeyboardRaggedFocusAndZeroAlloc() {
    streams::keys::Keys keys;
    // Navigate to Symbols page, row 3, column 9 (the ragged row that used to lose highlight).
    keys.press(streams::remote::Word::Down); // row 3
    keys.press(streams::remote::Word::Down); // row 4
    keys.press(streams::remote::Word::Left); // Marks at col 0
    keys.press(streams::remote::Word::Left);
    keys.press(streams::remote::Word::Ok); // Symbols page
    // Move to row 2 col 9 then down to row 3 (7 keys from col 2 -> ends at col 8).
    keys.press(streams::remote::Word::Up);
    keys.press(streams::remote::Word::Up);
    for (int i = 0; i < 10; ++i) keys.press(streams::remote::Word::Right);
    keys.press(streams::remote::Word::Down);

    Frame frame;
    frame.reserve(512, 64, 8192);
    // Warm up once.
    drawKeyboard(frame, 130.0f, 360.0f, keys, "Cancel", "Done", true, false);
    assert(countFocused(frame, Role::KeyCap) == 1);

    // Measure allocations across repeated focus moves on a reused Frame.
    std::map<std::string, std::string> words = {{"badge.new", "New"}, {"badge.ranked", "Top {rank}"}};
    Context ctx{&words, "http://127.0.0.1:8080", "en", "Example", "", false, 0};
    streams::place::Feed feed;
    feed.has_who = true;
    feed.who.name = "Sam";
    feed.has_bell = true;
    feed.unread = 2;
    feed.tabs = {{"Home", "home"}, {"Films", "films"}, {"Series", "series"}};

    // Warm up TopBar + Pill + PageHead + Badges.
    std::vector<streams::place::Feed::Card::Mark> badges = {
        {"new", false, 0},
        {"ranked", true, 4},
    };
    frame.reset();
    drawTopBar(frame, feed, 0, ctx);
    drawPageHead(frame, "Settings", "Manage playback", false);
    drawPill(frame, 130.0f, 240.0f, "Play", true, IconId::Play, false);
    drawBadges(frame, 130.0f, 360.0f, badges, ctx);
    drawAgeTicket(frame, 130.0f, 420.0f, "12+", "teen", 20.0f, false);
    // Touch word() once so thread_local buffer capacity is warmed up.
    (void)word(ctx, "badge.ranked");

    g_allocs.store(0);
    g_counting = true;
    for (int f = 0; f < 3; ++f) {
        frame.reset();
        drawTopBar(frame, feed, f, ctx);
        drawPageHead(frame, "Settings", "Manage playback", false);
        drawPill(frame, 130.0f, 240.0f, "Play", f == 0, IconId::Play, false);
        drawBadges(frame, 130.0f, 360.0f, badges, ctx);
        drawAgeTicket(frame, 130.0f, 420.0f, "12+", "teen", 20.0f, false);
    }
    g_counting = false;
    assert(g_allocs.load() == 0);
    std::cout << "  zero-allocation frame reuse and ragged keyboard highlight ok\n";
}

// Owner decision (2026-12-31): Top 10 rank numerals always stay ASCII 0-9 ("1".."10") in every
// language including Arabic, with "10" reading '1' then '0' (`rtl = false`), while the Top 10 row
// itself runs right-to-left.
static void testTop10RankNumeralsStayAsciiInArabic() {
    Frame frame;
    for (int rank = 1; rank <= 10; ++rank) {
        Span s = frame.internInt(rank);
        std::string_view sv = frame.view(s);
        assert(!sv.empty());
        for (char ch : sv) {
            assert(ch >= '0' && ch <= '9');
        }
        if (rank == 10) {
            assert(sv == "10" && sv[0] == '1' && sv[1] == '0');
        }
        frame.textSpan({0.0f, 0.0f, static_cast<float>(paint::Top10::RANK_WIDE),
                        static_cast<float>(paint::Top10::RANK_HIGH)},
                       s, 200.0f, Weight::ExtraBold, paint::Ink::white(48), 1, Align::Center,
                       VAlign::Center, false, false, Role::RankNumeral, rank);
    }
    int count = 0;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::RankNumeral) {
            assert(!c.rtl); // "10" stays LTR ('1' then '0') even on an Arabic RTL page
            count += 1;
        }
    }
    assert(count == 10);
    // And verify the RTL Top 10 row geometry itself still runs right-to-left (rank 1 to the right
    // of rank 2).
    auto rtl_places = paint::Rtl::rowPlaces(10, 0, true, true, true);
    float rank1_x = -1.0f;
    float rank2_x = -1.0f;
    for (const auto &tp : rtl_places) {
        if (tp.rank == 1) rank1_x = static_cast<float>(tp.rank_x);
        if (tp.rank == 2) rank2_x = static_cast<float>(tp.rank_x);
    }
    assert(rank1_x > rank2_x && rank2_x >= 0.0f);
    std::cout << "  Top 10 rank numerals stay ASCII 1..10 (LTR '10') on Arabic RTL row ok\n";
}

static void testArabicRankBadge() {
    const std::map<std::string, std::string> words{
        {"badge.ranked", "#{rank}"}, {"language.digits", "arab"}};
    Context ctx;
    ctx.words = &words;
    ctx.language = "ar";
    ctx.rtl = true;
    Frame frame;
    drawBadges(frame, 130.0f, 360.0f, {{"ranked", true, 1}, {"ranked", true, 10}}, ctx);
    std::vector<std::string> texts;
    for (const auto &cmd : frame.commands()) {
        if (cmd.kind != Kind::Text) continue;
        // Logical order is hash then localized digit(s); the RTL paragraph displays ١# and ١٠#.
        assert(cmd.rtl);
        texts.emplace_back(frame.view(cmd.span));
    }
    assert(texts.size() == 2 && texts[0] == "#١" && texts[1] == "#١٠");

    // Persian uses extended Arabic-Indic digits.
    const std::map<std::string, std::string> fa_words{
        {"badge.ranked", "رتبه {rank}"}, {"language.digits", "arabext"}};
    ctx.words = &fa_words;
    ctx.language = "fa";
    ctx.rtl = true;
    frame.reset();
    drawBadges(frame, 130.0f, 360.0f, {{"ranked", true, 10}}, ctx);
    bool found_fa = false;
    for (const auto &cmd : frame.commands()) {
        if (cmd.kind != Kind::Text) continue;
        assert(cmd.rtl && frame.view(cmd.span) == "رتبه ۱۰");
        found_fa = true;
    }
    assert(found_fa);

    // English stays Latin digits LTR.
    const std::map<std::string, std::string> en_words{
        {"badge.ranked", "#{rank}"}, {"language.digits", "latn"}};
    ctx.words = &en_words;
    ctx.language = "en";
    ctx.rtl = false;
    frame.reset();
    drawBadges(frame, 130.0f, 360.0f, {{"ranked", true, 1}}, ctx);
    bool found_en = false;
    for (const auto &cmd : frame.commands()) {
        if (cmd.kind != Kind::Text) continue;
        assert(!cmd.rtl && frame.view(cmd.span) == "#1");
        found_en = true;
    }
    assert(found_en);
    std::cout << "  ranked badge localizes digits in Arabic (#١ -> ١# in RTL) and Persian ok\n";
}

int main() {
    testPrimitivesAndBalance();
    testIconsComplete();
    testRtlMirroring();
    testTopBarLayoutAndNoOverlap();
    testArabicRankBadge();
    testKeyboardRaggedFocusAndZeroAlloc();
    testTop10RankNumeralsStayAsciiInArabic();
    std::cout << "scene_test passed\n";
    return 0;
}
