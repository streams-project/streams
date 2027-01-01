// Unit tests for Title Page scenes (Summary, Reactions, Credits, More Like This, Reminder).
#include <atomic>
#include <cassert>
#include <cstdlib>
#include <iostream>
#include <map>
#include <new>
#include <string>
#include <vector>

#include "title_scene.h"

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

static std::map<std::string, std::string> titleWords() {
    return {
        {"common.play", "Play"},
        {"common.back", "Back"},
        {"title.episodes_more", "Episodes & More"},
        {"title.more_like", "More Like This"},
        {"list.add", "My List"},
        {"list.added", "Added to My List"},
        {"title.resume", "Resume"},
        {"row.continue.remove", "Remove from row"},
        {"remind.me", "Remind Me"},
        {"remind.set", "Reminder Set"},
        {"player.down", "Not for me"},
        {"player.up", "I like this"},
        {"player.love", "Love this!"},
        {"title.starring", "Starring: {names}"},
        {"title.directed_by", "Directed by: {names}"},
    };
}

static void testTitleSummaryMoreLikeAndReminder() {
    auto words = titleWords();
    Context ctx{&words, "http://127.0.0.1:18080", "en", "Example", "2026-12-30", false, 0};

    streams::title::Detail detail;
    detail.key = "mv:pappen";
    detail.name = "Pappen Meadjar";
    detail.overview = "An invented story about Pappen Meadjar that only exists for tests.";
    detail.genres = {"Drama"};
    detail.year = 2023;
    detail.runtime_min = 100;
    detail.age_label = "15+";
    detail.age_tone = "adult";
    for (int i = 0; i < 24; ++i) {
        streams::place::Feed::Card c;
        c.key = "mv:m" + std::to_string(i);
        c.name = "Similar " + std::to_string(i);
        detail.more.push_back(c);
    }

    streams::title::Title title(detail, paint::Grid::ACROSS);
    Frame frame;
    frame.reserve(512, 64, 8192);

    // 1. Summary menu focus.
    TitleSceneView view{&title, false, false};
    buildTitleScene(frame, view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::MenuItem) == 1);

    // Zero allocations while moving focus on Summary (when no credits map allocations run).
    for (const auto &kv : words) (void)word(ctx, kv.first);
    g_allocs.store(0);
    g_counting = true;
    title.press(streams::remote::Word::Down);
    frame.reset();
    buildTitleScene(frame, view, ctx);
    title.press(streams::remote::Word::Up);
    frame.reset();
    buildTitleScene(frame, view, ctx);
    title.press(streams::remote::Word::Up); // Reactions row!
    frame.reset();
    buildTitleScene(frame, view, ctx);
    g_counting = false;
    assert(g_allocs.load() == 0);
    // Reaction tooltip pill + focused button emitted.
    assert(countFocused(frame, Role::Button) == 1);

    // 2. Open More Like This -> 24 posters, only rows 0..2 (12 posters) emitted; off-screen rows culled!
    title.press(streams::remote::Word::Down); // back to Menu (Play)
    title.press(streams::remote::Word::Down); // More Like This
    title.press(streams::remote::Word::Ok);
    assert(title.page() == streams::title::Page::More);
    frame.reset();
    buildTitleScene(frame, view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::FocusRing) == 1);
    int emitted_posters = 0;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::Tile) ++emitted_posters;
    }
    assert(emitted_posters == 8); // rows 0 and 1 visible (232..1070); row 2 starts at y=1080 and is culled!

    // 3. Reminder panel.
    frame.reset();
    buildReminderScene(frame, {"Coming Film", "Arriving 14 January", "", false, 0}, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::MenuItem) == 1);

    // 4. Continue Watching removal line shown only when detail.has_resume is set.
    {
        streams::title::Detail started = detail;
        started.more.clear();
        started.has_resume = true;
        started.resume_position_s = 300;
        streams::title::Title started_title(started, paint::Grid::ACROSS);
        TitleSceneView started_view{&started_title, false, false};
        frame.reset();
        buildTitleScene(frame, started_view, ctx);
        bool saw_remove = false;
        for (const auto &c : frame.commands()) {
            if (c.kind == Kind::Text && frame.view(c.span) == "Remove from row") saw_remove = true;
        }
        assert(saw_remove);
        started_title.press(streams::remote::Word::Down);
        started_title.press(streams::remote::Word::Down);
        assert(started_title.press(streams::remote::Word::Ok) == streams::title::Did::Hidden);
        frame.reset();
        buildTitleScene(frame, started_view, ctx);
        bool still_remove = false;
        for (const auto &c : frame.commands()) {
            if (c.kind == Kind::Text && frame.view(c.span) == "Remove from row") still_remove = true;
        }
        assert(!still_remove);
    }
    std::cout << "  title summary, reactions, zero-alloc, more-like culling, and reminder ok\n";
}

int main() {
    testTitleSummaryMoreLikeAndReminder();
    std::cout << "title_scene_test passed\n";
    return 0;
}
