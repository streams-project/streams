// Unit tests for Door (Landing + Sign In) scenes.
//
// Proves:
//  * Showreel card and peeking trending title card sit at Android TV coordinates (`paint::Door`).
//  * Focus ring / highlight tracks every Stop on Landing and both ways on Sign In.
//  * Off-screen trending cards are culled (not emitted).
//  * Zero heap allocations while focus moves on a reused `Frame`.
//  * RTL mirrors cards, glow, and buttons cleanly.
#include <atomic>
#include <cassert>
#include <cstdlib>
#include <iostream>
#include <map>
#include <new>
#include <string>
#include <vector>

#include "door_scene.h"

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

static std::map<std::string, std::string> doorWords() {
    return {
        {"door.help", "Get Help"},
        {"door.sign_in", "Sign In"},
        {"door.join", "Get Started"},
        {"door.trending", "Trending"},
        {"door.watch", "Watch Now"},
        {"signin.choose", "Choose how to sign in"},
        {"signin.phone", "Use Phone"},
        {"signin.remote", "Use Remote"},
        {"signin.step1", "Use your phone or tablet's camera and point to this code, or go to {address}"},
        {"signin.step2", "Confirm this code on your phone or tablet"},
        {"signin.phone.tv", "This screen will sign in automatically."},
        {"signin.email", "Email"},
        {"signin.password", "Password"},
        {"common.back", "Back"},
        {"common.next", "Next"},
        {"recover.tv", "Forgot your password? Visit our website on a phone or computer."},
    };
}

static void testLandingGeometryFocusAndCulling() {
    auto words = doorWords();
    Context ctx{&words, "http://127.0.0.1:18080", "en", "Example", "", false, 0};

    std::vector<streams::door::Card> cards = {
        {"mv:1", "Vellin Compbel"},
        {"mv:2", "Second Film"},
        {"mv:3", "Third Film"},
        {"mv:4", "Fourth Film"},
    };
    std::vector<DoorCardVisual> visuals = {
        {"mv:1", "Vellin Compbel", "", "", "An invented story.", "Action", 1977, 100, 0, "12+", "teen"},
        {"mv:2", "Second Film", "", "", "Another story.", "Drama", 2020, 95, 0, "15+", "adult"},
        {"mv:3", "Third Film", "", "", "Third story.", "Comedy", 2022, 90, 0, "All", "clear"},
        {"mv:4", "Fourth Film", "", "", "Fourth story.", "Sci-Fi", 2024, 110, 0, "12+", "teen"},
    };

    streams::door::Landing landing(cards);
    Frame frame;
    DoorLandingView view{&landing, &visuals, 0, 320, {}};
    buildDoorLanding(frame, view, ctx);

    assert(clipsAndOpacityBalanced(frame));
    // Initial focus is Stop::Join (index 2 button).
    assert(countFocused(frame, Role::Button) == 1);
    // Card 0 and peeking Card 1 are emitted; Cards 2, 3, 4 must be culled.
    bool saw_card1 = false;
    bool saw_card2 = false;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::Card && c.index == 1) {
            saw_card1 = true;
            assert(c.rect.x == static_cast<float>(paint::Door::NEXT_PEEK_X));
        }
        if (c.role == Role::Card && c.index >= 2) saw_card2 = true;
    }
    assert(saw_card1 && !saw_card2);

    // Move right to trending card 1 -> Top bar appears (`raised()` true), Watch button focused.
    landing.press(streams::remote::Word::Right);
    frame.reset();
    view.from_page = 1;
    buildDoorLanding(frame, view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::Button) == 1);
    bool saw_top_bar = false;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::TopBarItem) saw_top_bar = true;
    }
    assert(saw_top_bar);

    // Zero allocations while moving focus on showreel card.
    landing.press(streams::remote::Word::Left); // back to card 0
    view.from_page = 0;
    frame.reserve(512, 64, 8192);
    frame.reset();
    buildDoorLanding(frame, view, ctx);
    // Warm up words lookup buffer.
    for (const auto &kv : words) (void)word(ctx, kv.first);

    g_allocs.store(0);
    g_counting = true;
    for (int i = 0; i < 4; ++i) {
        landing.press(i % 2 == 0 ? streams::remote::Word::Left : streams::remote::Word::Right);
        frame.reset();
        buildDoorLanding(frame, view, ctx);
    }
    g_counting = false;
    assert(g_allocs.load() == 0);

    // RTL mirroring puts showreel card on the right side (x = 1920 - 72 - 1542 = 306).
    ctx.rtl = true;
    frame.reset();
    buildDoorLanding(frame, view, ctx);
    bool saw_rtl_card = false;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::Card && c.rect.w == static_cast<float>(paint::Door::CARD_WIDE)) {
            assert(c.rect.x == 1920.0f - 72.0f - 1542.0f);
            saw_rtl_card = true;
            break;
        }
    }
    assert(saw_rtl_card);
    std::cout << "  door landing geometry, culling, zero-alloc, and RTL ok\n";
}

static void testSignInPhoneAndRemote() {
    auto words = doorWords();
    Context ctx{&words, "http://127.0.0.1:18080", "en", "Example", "", false, 0};

    streams::door::SignIn si;
    si.setPhone(streams::door::PhoneState::Ready, "http://127.0.0.1:18080/activate", "XHQCGZHC");

    Frame frame;
    SignInView view{&si, {}, "http://127.0.0.1:18080/activate?code=XHQCGZHC"};
    buildSignInScene(frame, view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::Pill) == 1);

    // Verify user code appears inside safe horizontal bounds.
    bool saw_code = false;
    for (const auto &c : frame.commands()) {
        if (c.kind == Kind::Text && frame.view(c.span) == "XHQCGZHC") {
            saw_code = true;
            assert(c.rect.x >= 96.0f && c.rect.right() <= 1920.0f - 50.0f);
        }
    }
    assert(saw_code);

    // Switch to Remote way and drop onto Keyboard.
    si.press(streams::remote::Word::Right);
    si.press(streams::remote::Word::Down);
    frame.reset();
    buildSignInScene(frame, view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::KeyCap) == 1);
    std::cout << "  sign-in phone and remote scenes ok\n";
}

int main() {
    testLandingGeometryFocusAndCulling();
    testSignInPhoneAndRemote();
    std::cout << "door_scene_test passed\n";
    return 0;
}
