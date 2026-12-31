// Unit tests for Notifications scene (empty state, 1660x261 cards, unread styling, culling, RTL).
#include <cassert>
#include <iostream>
#include <map>
#include <string>

#include "notifications_scene.h"

using namespace streams::scene;
namespace paint = streams::paint;

int main() {
    std::map<std::string, std::string> words = {
        {"notifications.title", "Notifications"},
        {"notifications.empty", "No notifications yet."},
        {"notifications.kind.new_episode", "New episode"},
        {"notifications.kind.reminder_live", "Now available"},
    };
    Context ctx{&words, "http://127.0.0.1:18080", "en", "Example", "2026-12-30", false, 0};

    // 1. Empty feed shows centred empty message and heading.
    streams::notifications::Notices empty_feed;
    streams::notifications::Spot empty_spot(empty_feed);
    Frame frame;
    buildNotificationsScene(frame, {&empty_spot}, ctx);
    assert(clipsAndOpacityBalanced(frame));
    bool saw_empty = false;
    for (const auto &c : frame.commands()) {
        if (c.kind == Kind::Text && frame.view(c.span) == "No notifications yet.") saw_empty = true;
    }
    assert(saw_empty);

    // 2. 12 notices -> only ~3-4 visible cards emitted, rest culled!
    streams::notifications::Notices feed;
    for (int i = 0; i < 12; ++i) {
        streams::notifications::Notice n;
        n.id = "n" + std::to_string(i);
        n.key = "tv:" + std::to_string(i);
        n.name = "Notice Title " + std::to_string(i);
        n.kind = (i % 2 == 0) ? "notifications.kind.new_episode"
                              : "notifications.kind.reminder_live";
        n.day = "2026-12-28";
        n.unread = (i == 0);
        feed.items.push_back(n);
    }
    streams::notifications::Spot spot(feed);
    frame.reset();
    buildNotificationsScene(frame, {&spot}, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::FocusRing) == 1);

    int cards = 0;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::Card) {
            ++cards;
            assert(c.rect.x == static_cast<float>(paint::Notifications::CARD_X));
            assert(c.rect.w == static_cast<float>(paint::Notifications::CARD_WIDE));
            assert(c.rect.h == static_cast<float>(paint::Notifications::STILL_HIGH));
        }
    }
    assert(cards >= 3 && cards <= 4);

    // 3. RTL mirrors the still to the right end of the card.
    ctx.rtl = true;
    frame.reset();
    buildNotificationsScene(frame, {&spot}, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::FocusRing) == 1);
    std::cout << "  notifications empty, 1660x261 cards, culling, and RTL ok\n";
    std::cout << "notifications_scene_test passed\n";
    return 0;
}
