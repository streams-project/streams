// Unit tests for the Profile Gate scenes (Chooser, PIN, Editor, Adder).
#include <atomic>
#include <cassert>
#include <cstdlib>
#include <iostream>
#include <map>
#include <new>
#include <string>
#include <vector>

#include "gate_scene.h"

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

static std::map<std::string, std::string> gateWords() {
    return {
        {"profiles.choose", "Choose a Profile"},
        {"profile.add", "Add Profile"},
        {"profile.add.help", "Enter a name for the new profile."},
        {"profile.add.kids", "Is this a Kids profile?"},
        {"profile.add.kids.no", "Standard"},
        {"profile.add.kids.yes", "Kids"},
        {"profile.badge.kids", "KIDS"},
        {"profile.pin.enter", "Enter your PIN"},
        {"profile.edit", "Edit Profile"},
        {"profile.edit.help", "Choose what to change."},
        {"profile.name", "Name"},
        {"profile.icon", "Picture"},
        {"profile.language", "Language"},
        {"profile.language.help", "Choose a display language."},
        {"profile.lock", "Profile Lock"},
        {"profile.lock.remove", "Remove Lock"},
        {"profile.delete", "Delete Profile"},
        {"profile.age.kids", "Kids"},
        {"profile.age.kids.help", "Only titles suitable for children."},
        {"common.cancel", "Cancel"},
        {"common.next", "Next"},
        {"common.done", "Done"},
    };
}

static void testChooserFocusZeroAllocAndRtl() {
    auto words = gateWords();
    Context ctx{&words, "http://127.0.0.1:18080", "en", "Example", "2026-12-30", false, 0};

    std::vector<streams::gate::Person> people = {
        {"p1", "Test", "", false, true, "en", true, ""},
        {"p2", "Kids", "", true, false, "en", false, ""},
    };
    streams::gate::FeatureItem feat;
    feat.key = "mv:1";
    feat.name = "Norric Orchcot";

    streams::gate::Gate gate(people, 5, 4, false);
    GateView view{&gate, &feat, "Crime"};
    Frame frame;
    frame.reserve(512, 32, 8192);
    buildGateScene(frame, view, ctx);

    assert(clipsAndOpacityBalanced(frame));
    // Profile 0 has the white focus ring at (193, 168, 194, 194).
    assert(countFocused(frame, Role::FocusRing) == 1);
    bool found_ring = false;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::FocusRing && c.focused) {
            assert(c.rect.x == static_cast<float>(paint::Profile::FACE_LARGE_X));
            assert(c.rect.w == static_cast<float>(paint::Profile::FACE_LARGE));
            found_ring = true;
        }
    }
    assert(found_ring);

    // Press Left -> pencil focused, face focus ring gone.
    gate.press(streams::remote::Word::Left);
    frame.reset();
    buildGateScene(frame, view, ctx);
    assert(countFocused(frame, Role::FocusRing) == 0);
    assert(countFocused(frame, Role::Button) == 1);

    // Zero heap allocations while moving focus on chooser.
    for (const auto &kv : words) (void)word(ctx, kv.first);
    g_allocs.store(0);
    g_counting = true;
    for (int i = 0; i < 4; ++i) {
        gate.press(i % 2 == 0 ? streams::remote::Word::Down : streams::remote::Word::Up);
        frame.reset();
        buildGateScene(frame, view, ctx);
    }
    g_counting = false;
    assert(g_allocs.load() == 0);

    // RTL puts profile column on the right.
    ctx.rtl = true;
    frame.reset();
    buildGateScene(frame, view, ctx);
    bool rtl_ring = false;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::FocusRing && c.focused) {
            assert(c.rect.x > 1400.0f);
            rtl_ring = true;
        }
    }
    assert(rtl_ring);
    std::cout << "  gate chooser focus, zero-alloc, and RTL ok\n";
}

static void testPinEditorAndAdder() {
    auto words = gateWords();
    Context ctx{&words, "http://127.0.0.1:18080", "en", "Example", "2026-12-30", false, 0};

    std::vector<streams::gate::Person> people = {
        {"p1", "Test", "", false, true, "en", true, ""},
        {"p2", "Kids", "", true, false, "en", false, ""},
    };
    streams::gate::Gate gate(people, 5, 4, false);
    GateView view{&gate, nullptr, {}};
    Frame frame;

    // 1. Open PIN panel on locked profile 0.
    gate.press(streams::remote::Word::Ok);
    assert(gate.step() == streams::gate::Step::Pin);
    buildGateScene(frame, view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::KeyCap) == 1);

    // 2. Back out, move to profile 1 (unlocked), press Left -> pencil -> Ok -> Edit Menu.
    gate.press(streams::remote::Word::Back);
    gate.press(streams::remote::Word::Down);
    gate.press(streams::remote::Word::Left);
    gate.press(streams::remote::Word::Ok);
    assert(gate.step() == streams::gate::Step::Edit);
    frame.reset();
    buildGateScene(frame, view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::MenuItem) == 1);

    gate.press(streams::remote::Word::Down);
    gate.press(streams::remote::Word::Ok);
    assert(gate.editor()->step() == streams::gate::EditProfile::EditStep::Language);
    frame.reset();
    buildGateScene(frame, view, ctx);
    bool language_heading = false;
    bool saw_edit_heading = false;
    for (const auto &cmd : frame.commands()) {
        if (cmd.role == Role::Heading && frame.view(cmd.span) == "Language") language_heading = true;
        if (cmd.role == Role::Heading && frame.view(cmd.span) == "Edit Profile") saw_edit_heading = true;
    }
    assert(language_heading && !saw_edit_heading);
    gate.press(streams::remote::Word::Back);

    // 3. Back out, move down to Add Profile -> Ok -> Add Name keyboard.
    gate.press(streams::remote::Word::Back);
    gate.press(streams::remote::Word::Down);
    gate.press(streams::remote::Word::Ok);
    assert(gate.step() == streams::gate::Step::Add);
    frame.reset();
    buildGateScene(frame, view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::KeyCap) == 1);
    std::cout << "  gate PIN, editor, and adder scenes ok\n";
}

int main() {
    testChooserFocusZeroAllocAndRtl();
    testPinEditorAndAdder();
    std::cout << "gate_scene_test passed\n";
    return 0;
}
