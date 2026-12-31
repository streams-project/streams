// Unit tests for Episodes scene (season rail, 459x261 episode cards, progress bar, culling, zero-alloc).
#include <atomic>
#include <cassert>
#include <cstdlib>
#include <iostream>
#include <map>
#include <new>
#include <string>
#include <vector>

#include "episodes_scene.h"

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

int main() {
    std::map<std::string, std::string> words = {
        {"title.season.number", "Season {n}"},
        {"title.episodes.count", "{n} episodes"},
        {"title.episode", "Episode {n}"},
    };
    Context ctx{&words, "http://127.0.0.1:18080", "en", "Example", "2026-12-30", false, 0};

    streams::title::Detail detail;
    detail.key = "tv:twin";
    detail.name = "Twin Series";
    detail.genres = {"Comedy"};
    detail.year = 2020;
    detail.age_label = "All";
    detail.age_tone = "clear";
    detail.seasons = {{1, 20}, {2, 12}};

    streams::title::Episodes eps(detail);
    std::vector<streams::title::Episode> list;
    for (int i = 1; i <= 20; ++i) {
        streams::title::Episode e;
        e.number = i;
        e.name = "Episode Title " + std::to_string(i);
        e.overview = "An episode overview.";
        e.runtime_min = 45;
        e.has_percent = (i == 1);
        e.percent = (i == 1) ? 60 : 0;
        list.push_back(e);
    }
    eps.arrived(1, list);

    Frame frame;
    frame.reserve(512, 64, 8192);
    EpisodesSceneView view{&detail, &eps};
    buildEpisodesScene(frame, view, ctx);

    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::FocusRing) == 1);

    // 20 episodes in season 1 -> only visible episodes (~4) emitted; rest culled!
    int emitted = 0;
    bool saw_progress = false;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::Tile) {
            ++emitted;
            assert(c.rect.x == static_cast<float>(paint::Episodes::STILL_X));
            assert(c.rect.w == static_cast<float>(paint::Episodes::STILL_WIDE));
            assert(c.rect.h == static_cast<float>(paint::Episodes::STILL_HIGH));
        }
        if (c.role == Role::ProgressFill) saw_progress = true;
    }
    assert(emitted >= 3 && emitted <= 5);
    assert(saw_progress);

    // Zero allocations while stepping down episodes and over to the season rail!
    for (const auto &kv : words) (void)word(ctx, kv.first);
    g_allocs.store(0);
    g_counting = true;
    eps.press(streams::remote::Word::Down);
    frame.reset();
    buildEpisodesScene(frame, view, ctx);
    eps.press(streams::remote::Word::Left); // season rail
    frame.reset();
    buildEpisodesScene(frame, view, ctx);
    g_counting = false;
    assert(g_allocs.load() == 0);
    assert(countFocused(frame, Role::MenuItem) == 1);
    assert(countFocused(frame, Role::FocusRing) == 0);

    // RTL puts stills on the left half of the screen.
    ctx.rtl = true;
    frame.reset();
    buildEpisodesScene(frame, view, ctx);
    bool rtl_still = false;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::Tile) {
            assert(c.rect.x == 1920.0f - 775.0f - 459.0f);
            rtl_still = true;
        }
    }
    assert(rtl_still);
    std::cout << "  episodes geometry, culling, progress, zero-alloc, and RTL ok\n";
    std::cout << "episodes_scene_test passed\n";
    return 0;
}
