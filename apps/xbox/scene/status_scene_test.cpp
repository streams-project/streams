// Tests for Waiting, Empty, Problem, and Lost status scenes.
#include "status_scene.h"

#include <atomic>
#include <cstdlib>
#include <iostream>
#include <new>

#include "../surfaces/remote/paint.h"

namespace {

std::atomic<bool> g_count_allocs{false};
std::atomic<std::size_t> g_allocs{0};

} // namespace

void *operator new(std::size_t n) {
    if (g_count_allocs.load(std::memory_order_relaxed)) {
        g_allocs.fetch_add(1, std::memory_order_relaxed);
    }
    if (void *p = std::malloc(n)) {
        return p;
    }
    throw std::bad_alloc();
}

void operator delete(void *p) noexcept { std::free(p); }
void operator delete(void *p, std::size_t) noexcept { std::free(p); }

namespace {

using namespace streams::scene;
using streams::help::Problem;
using streams::help::ProblemKind;
using streams::help::Words;
using streams::place::Feed;

int fails = 0;

void check(bool cond, const char *msg) {
    if (!cond) {
        std::cerr << "FAIL: " << msg << "\n";
        ++fails;
    }
}

Feed makeFeed() {
    Feed f;
    f.has_who = true;
    f.who.name = "Alex";
    f.has_bell = true;
    f.active = 0;
    f.tabs = {{"Home", "home"}, {"Series", "series"}, {"Films", "films"}, {"My Streams", "list"}};
    return f;
}

bool hasText(const Frame &frame, std::string_view needle) {
    for (const auto &c : frame.commands()) {
        if (c.kind == Kind::Text && frame.view(c.span) == needle) {
            return true;
        }
    }
    return false;
}

const Command *firstFocused(const Frame &frame) {
    for (const auto &c : frame.commands()) {
        if (c.focused) {
            return &c;
        }
    }
    return nullptr;
}

void checkSafeArea(const Frame &frame, const char *label) {
    for (const auto &c : frame.commands()) {
        if (c.kind == Kind::Text || c.role == Role::Pill) {
            if (!c.rect.inside({40.0f, 10.0f, static_cast<float>(streams::paint::Ref::W) - 80.0f,
                                static_cast<float>(streams::paint::Ref::H) - 20.0f})) {
                std::cerr << "FAIL: " << label << " outside safe area (" << c.rect.x << ","
                          << c.rect.y << "," << c.rect.w << "," << c.rect.h << ")\n";
                ++fails;
                return;
            }
        }
    }
}

} // namespace

int main() {
    Frame frame;
    Context ctx;
    ctx.rtl = false;

    // 1. Waiting with no tabs: pure black background only, nothing focused.
    {
        Feed empty_feed;
        buildWaitingScene(frame, empty_feed, ctx);
        check(frame.commands().size() == 1, "waiting with no tabs emits only background");
        check(frame.commands()[0].color == streams::paint::Ink::BACK,
              "waiting background is Ink::BACK");
        check(firstFocused(frame) == nullptr, "waiting has no focused element");
        check(clipsAndOpacityBalanced(frame), "waiting clips balanced");
    }

    // 2. Waiting with tabs: lit TopBar + no focusable item focused.
    {
        Feed f = makeFeed();
        buildWaitingScene(frame, f, ctx);
        check(hasText(frame, "Home"), "waiting with tabs draws TopBar");
        check(firstFocused(frame) == nullptr, "waiting with tabs keeps focus unfocused (-1)");
        checkSafeArea(frame, "waiting");
    }

    // 3. Empty page with TopBar focused on My Streams.
    {
        Feed f = makeFeed();
        f.active = 3;
        buildEmptyScene(frame, &f, 3, "Titles you save, like or start will show up here.", ctx);
        check(hasText(frame, "Titles you save, like or start will show up here."),
              "empty scene draws message");
        const Command *foc = firstFocused(frame);
        check(foc != nullptr && foc->role == Role::TopBarItem && foc->index == 3,
              "empty scene focuses active TopBar tab");
        checkSafeArea(frame, "empty");
    }

    // 4. Problem (NotFound has button, Upgrade omits button).
    {
        Words words;
        words["problem.not_found"] = "Page not found";
        words["problem.not_found.help"] = "This screen is not here anymore.";
        words["nav.home"] = "Home";
        words["problem.upgrade"] = "Update required";
        words["problem.upgrade.help"] = "Please update the app to continue.";

        Problem nf(ProblemKind::NotFound);
        buildProblemScene(frame, nf, words, ctx);
        check(hasText(frame, "Page not found"), "NotFound heading drawn");
        check(hasText(frame, "This screen is not here anymore."), "NotFound line drawn");
        const Command *foc = firstFocused(frame);
        check(foc != nullptr && foc->role == Role::Pill, "NotFound focuses Home pill");
        checkSafeArea(frame, "problem-not-found");

        Problem up(ProblemKind::Upgrade);
        buildProblemScene(frame, up, words, ctx);
        check(hasText(frame, "Update required"), "Upgrade heading drawn");
        check(firstFocused(frame) == nullptr, "Upgrade omits button when none defined");
        checkSafeArea(frame, "problem-upgrade");
    }

    // 5. Lost screen: falls back to offline_words when server words are empty, and still draws
    //    server + retry capsule when both maps are empty.
    {
        Words empty_words;
        Words offline;
        offline["error.no_server"] = "Can't reach the server";
        offline["problem.retry"] = "Try Again";

        buildLostScene(frame, "https://stream.example.org", empty_words, &offline, ctx);
        check(hasText(frame, "Can't reach the server"), "Lost uses offline error.no_server");
        check(hasText(frame, "https://stream.example.org"), "Lost always draws server address");
        check(hasText(frame, "Try Again"), "Lost uses offline problem.retry");
        const Command *foc = firstFocused(frame);
        check(foc != nullptr && foc->role == Role::Pill, "Lost focuses retry capsule");
        checkSafeArea(frame, "lost-offline");

        buildLostScene(frame, "https://stream.example.org", empty_words, nullptr, ctx);
        check(hasText(frame, "https://stream.example.org"),
              "Lost draws server even with zero words");
        check(firstFocused(frame) != nullptr && firstFocused(frame)->role == Role::Pill,
              "Lost keeps focused retry button even with empty words");
    }

    // 6. Zero heap allocations on repeated redraws using string_view entrypoints.
    {
        buildLostScene(frame, "Can't reach the server", "https://stream.example.org", "Try Again",
                       ctx);
        g_allocs.store(0);
        g_count_allocs.store(true);
        for (int i = 0; i < 6; ++i) {
            buildLostScene(frame, "Can't reach the server", "https://stream.example.org",
                           "Try Again", ctx);
            buildProblemScene(frame, "No connection", "Check your network.", "Try Again", ctx);
        }
        g_count_allocs.store(false);
        check(g_allocs.load() == 0, "status scene redraws perform 0 heap allocations");
    }

    // 7. RTL mirroring keeps centred elements centred and flips TopBar.
    {
        Context rtl_ctx;
        rtl_ctx.rtl = true;
        Feed f = makeFeed();
        buildEmptyScene(frame, &f, 0, "Empty RTL", rtl_ctx);
        bool found_rtl_text = false;
        for (const auto &c : frame.commands()) {
            if (c.kind == Kind::Text && c.rtl) {
                found_rtl_text = true;
                break;
            }
        }
        check(found_rtl_text, "RTL text commands carry rtl=true");
        checkSafeArea(frame, "empty-rtl");
    }

    if (fails > 0) {
        std::cerr << fails << " status scene checks failed\n";
        return 1;
    }
    std::cout << "status_scene_test passed\n";
    return 0;
}
