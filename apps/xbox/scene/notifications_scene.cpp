#include "notifications_scene.h"

#include <string>

#include "parts.h"

namespace streams::scene {

void buildNotificationsScene(Frame &frame, const NotificationsSceneView &view, const Context &ctx) {
    namespace N = paint::Notifications;
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);

    // Heading only (`NoticesView.java:96`, no unread-count subtitle).
    drawPageHead(frame, word(ctx, "notifications.title"), {}, ctx.rtl);
    if (view.spot == nullptr) return;

    const auto &spot = *view.spot;
    const auto &feed = spot.feed();
    constexpr float first_y = static_cast<float>(N::FIRST_Y); // 203

    if (feed.items.empty()) {
        frame.text({0.0f, first_y, static_cast<float>(paint::Ref::W),
                    static_cast<float>(paint::Ref::H) - first_y},
                   word(ctx, "notifications.empty"), 30.0f, Weight::Normal, paint::Ink::MUTED, 2,
                   Align::Center, VAlign::Center, true, ctx.rtl, Role::Body);
        return;
    }

    frame.pushClip({0.0f, first_y, static_cast<float>(paint::Ref::W),
                    static_cast<float>(paint::Ref::H) - first_y},
                   0.0f);

    float scroll_y = static_cast<float>(spot.scrolled() * N::STEP);
    float card_r = static_cast<float>(paint::Corner::card());
    constexpr float small_type = 30.0f;
    constexpr float name_type = 44.0f;
    constexpr float block_h = small_type + N::GAP + name_type + N::GAP + small_type; // 154
    constexpr float words_top = (static_cast<float>(N::STILL_HIGH) - block_h) * 0.5f; // 53.5

    for (int i = 0; i < feed.size(); ++i) {
        float y = first_y + static_cast<float>(i * N::STEP) - scroll_y;
        if (y + N::STILL_HIGH < first_y || y > paint::Ref::H) {
            continue; // Off-screen notice card culled.
        }

        const auto &n = feed.items[static_cast<std::size_t>(i)];
        bool on = (i == spot.at());
        Rect card_r_box = mirrorX({static_cast<float>(N::CARD_X), y,
                                   static_cast<float>(N::CARD_WIDE),
                                   static_cast<float>(N::STILL_HIGH)},
                                  ctx.rtl);

        frame.pushClip(card_r_box, card_r);
        frame.fillRect(card_r_box, card_r, paint::Ink::RAISED, Role::Card, i, on);

        // 459x261 still at card start (`NoticesView.java:318`).
        Rect still_r = mirrorX({static_cast<float>(N::CARD_X), y, static_cast<float>(N::STILL_WIDE),
                                static_cast<float>(N::STILL_HIGH)},
                               ctx.rtl);
        if (!n.still.empty()) {
            frame.picture(still_r, n.still, Crop::Cover, 0.0f, 1.0f, paint::Ink::PLATE, Role::None,
                          i);
        } else {
            frame.fillRect(still_r, 0.0f, paint::Ink::PLATE);
        }

        // Kind (Accent Bold 30), Name (White/Muted ExtraBold 44), Day (Muted 30).
        float wx = static_cast<float>(N::CARD_X + N::WORDS_AT);
        float ww = static_cast<float>(N::WORDS_WIDE);
        std::string_view kind_w = word(ctx, n.kind);
        if (!kind_w.empty()) {
            frame.text(mirrorX({wx, y + words_top, ww, 36.0f}, ctx.rtl), kind_w, small_type,
                       Weight::Bold, paint::Ink::ACCENT, 1, Align::Start, VAlign::Center, true,
                       ctx.rtl, Role::Body, i);
        }
        frame.text(mirrorX({wx, y + words_top + small_type + N::GAP, ww, 52.0f}, ctx.rtl), n.name,
                   name_type, Weight::ExtraBold, n.unread ? kWhite : paint::Ink::MUTED, 1,
                   Align::Start, VAlign::Center, true, ctx.rtl, Role::Heading, i);

        std::string day_w = n.dayWords(std::string(ctx.language));
        if (!day_w.empty()) {
            frame.text(mirrorX({wx, y + words_top + small_type + N::GAP + name_type + N::GAP, ww,
                                36.0f},
                               ctx.rtl),
                       day_w, small_type, Weight::Normal, paint::Ink::MUTED, 1, Align::Start,
                       VAlign::Center, true, ctx.rtl, Role::Body, i);
        }
        frame.popClip();

        // Full-card 3px white focus outline (`NoticesView.java:328`).
        if (on) {
            frame.strokeRect(card_r_box, card_r, kWhite, static_cast<float>(N::EDGE),
                             Role::FocusRing, i, true);
        }
    }

    frame.popClip();
}

} // namespace streams::scene
