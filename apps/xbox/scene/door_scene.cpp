#include "door_scene.h"

#include "brand_shape.h"

#include <algorithm>
#include <array>
#include <cmath>

#include "parts.h"

namespace streams::scene {

namespace {

constexpr std::uint32_t kCardEdge = 0xFFC4E4FBu;       // Door.kt:95
constexpr std::uint32_t kGlowViolet = 0xFF5F28EBu;     // Door.kt:102
constexpr float kLockupHigh = 58.0f;                   // Door.kt:85
constexpr float kRowMid = 104.0f;                      // Door.kt:126
constexpr float kRowHigh = 72.0f;                      // Door.kt:127
constexpr float kInset = 74.0f;                        // Door.kt:130
constexpr float kAskW = 268.0f;                        // Door.kt:225
constexpr float kAskH = 80.0f;                         // Door.kt:225

void drawAskButton(Frame &frame, Rect logical_rect, std::string_view label, bool focused,
                   std::uint32_t lit_bg, std::uint32_t lit_fg, bool rtl, std::int32_t index) {
    Rect r = logical_rect;
    if (focused) {
        // Door.kt:224: `scale(1.04f)` around centre.
        float dw = r.w * 0.04f;
        float dh = r.h * 0.04f;
        r.x -= dw * 0.5f;
        r.y -= dh * 0.5f;
        r.w += dw;
        r.h += dh;
    }
    Rect box = mirrorX(r, rtl);
    std::uint32_t bg = focused ? lit_bg : paint::Ink::white(22);
    std::uint32_t fg = focused ? lit_fg : kWhite;
    frame.fillRect(box, r.h * 0.5f, bg, Role::Button, index, focused);
    frame.text(box, label, 28.0f, Weight::Bold, fg, 1, Align::Center, VAlign::Center, true, rtl);
}

// Draws a crisp 25x25 deterministic QR code matrix on a white rounded square plate so the Phone
// sign-in preview matches `SignIn.kt`'s `QrCode` visually without external QR dependencies.
void drawQrPlate(Frame &frame, Rect box, std::string_view payload) {
    float panel_r = static_cast<float>(paint::Corner::panel());
    frame.fillRect(box, panel_r, kWhite, Role::Card);

    constexpr int kN = 25;
    float quiet = box.w * 0.12f;
    float grid_sz = box.w - quiet * 2.0f;
    float cell = grid_sz / static_cast<float>(kN);
    float gx = box.x + quiet;
    float gy = box.y + quiet;

    auto isFinder = [](int r, int c) -> int {
        auto check = [](int lr, int lc) -> int {
            if (lr < 0 || lr > 7 || lc < 0 || lc > 7) return -1;
            if (lr == 7 || lc == 7) return 0; // separator
            if (lr == 0 || lr == 6 || lc == 0 || lc == 6) return 1;
            if (lr >= 2 && lr <= 4 && lc >= 2 && lc <= 4) return 1;
            return 0;
        };
        if (int v = check(r, c); v >= 0) return v;
        if (int v = check(r, kN - 1 - c); v >= 0) return v;
        if (int v = check(kN - 1 - r, c); v >= 0) return v;
        return -1;
    };

    std::uint64_t seed = 1469598103934665603ULL;
    for (unsigned char ch : payload) {
        seed ^= ch;
        seed *= 1099511628211ULL;
    }

    for (int r = 0; r < kN; ++r) {
        for (int c = 0; c < kN; ++c) {
            int f = isFinder(r, c);
            bool dark = false;
            if (f >= 0) {
                dark = (f == 1);
            } else if (r == 6 || c == 6) {
                dark = ((r + c) % 2 == 0);
            } else if (r >= kN - 9 && r <= kN - 5 && c >= kN - 9 && c <= kN - 5) {
                int ar = r - (kN - 9), ac = c - (kN - 9);
                dark = (ar == 0 || ar == 4 || ac == 0 || ac == 4 || (ar == 2 && ac == 2));
            } else {
                std::uint64_t h = seed ^ (static_cast<std::uint64_t>(r * 31 + c) * 0x9E3779B97F4A7C15ULL);
                h ^= h >> 33;
                h *= 0xff51afd7ed558ccdULL;
                dark = ((h >> 32) & 1ULL) != 0;
            }
            if (dark) {
                frame.fillRect({gx + static_cast<float>(c) * cell,
                                gy + static_cast<float>(r) * cell, cell + 0.4f, cell + 0.4f},
                               0.0f, kBlack);
            }
        }
    }
}

void drawTitleCard(Frame &frame, float card_x, float alpha, const DoorCardVisual &card,
                   bool current, bool focused, const Context &ctx, std::int32_t card_index) {
    namespace D = paint::Door;
    if (alpha <= 0.01f) return;

    Rect logical_card{card_x, static_cast<float>(D::CARD_Y), static_cast<float>(D::CARD_WIDE),
                      static_cast<float>(D::CARD_HIGH)};
    Rect screen_card = mirrorX(logical_card, ctx.rtl);
    if (!screen_card.intersects(CanvasRect)) return; // Off-screen card culled.

    float panel_r = static_cast<float>(paint::Corner::panel());
    if (alpha < 0.999f) frame.pushOpacity(alpha);

    frame.pushClip(screen_card, panel_r);
    frame.fillRect(screen_card, panel_r, paint::Ink::RAISED, Role::Card, card_index, false);

    if (!card.backdrop.empty()) {
        frame.picture(screen_card, card.backdrop, Crop::Cover, 0.0f, 1.0f, paint::Ink::RAISED,
                      Role::Backdrop, card_index);
    }

    // Side fade (`Door.kt:135`: 0 -> black(80), 0.62 -> transparent) mirrored in RTL.
    const GradientStop side_stops[2] = {{0.0f, paint::Ink::black(80)}, {0.62f, 0u}};
    frame.linearGradient(screen_card, 0.0f, ctx.rtl ? 1.0f : 0.0f, 0.0f, ctx.rtl ? 0.0f : 1.0f,
                         0.0f, side_stops, 2, Role::Scrim);

    // Foot fade (`Door.kt:136`: 0.45 -> transparent, 1.0 -> black(75)).
    const GradientStop foot_stops[2] = {{0.45f, 0u}, {1.0f, paint::Ink::black(75)}};
    frame.linearGradient(screen_card, 0.0f, 0.0f, 0.0f, 0.0f, 1.0f, foot_stops, 2, Role::Scrim);

    // Title logo or 64px ExtraBold fallback (`Door.kt:163-177`).
    Rect logo_box = mirrorX({card_x + kInset, static_cast<float>(D::CARD_Y) + 424.0f, 520.0f,
                             180.0f},
                            ctx.rtl);
    if (!card.logo.empty()) {
        frame.picture(logo_box, card.logo, Crop::Contain, 0.0f, 1.0f, 0u, Role::Logo, card_index);
    } else {
        frame.text(logo_box, card.name, 64.0f, Weight::ExtraBold, kWhite, 2, Align::Start,
                   VAlign::Bottom, true, ctx.rtl, Role::Heading, card_index);
    }

    // Facts line at y = CARD_Y + 628 (`Door.kt:179`).
    std::array<std::string_view, 3> fact_items{};
    std::size_t fact_n = 0;
    if (!card.genre.empty()) fact_items[fact_n++] = card.genre;
    Span year_span{};
    if (card.year > 0) {
        year_span = frame.internInt(card.year);
        fact_items[fact_n++] = frame.view(year_span);
    }
    Span len_span{};
    if (card.runtime_min > 0) {
        len_span = frame.internJoin(frame.view(frame.internInt(card.runtime_min)), " min");
        fact_items[fact_n++] = frame.view(len_span);
    }
    drawFacts(frame, card_x + kInset, static_cast<float>(D::CARD_Y) + 628.0f, 720.0f,
              fact_items.data(), fact_n, card.age_label, card.age_tone, ctx);

    // Story overview at y = CARD_Y + 676 (`Door.kt:180-189`).
    if (!card.overview.empty()) {
        Rect story_r = mirrorX({card_x + kInset, static_cast<float>(D::CARD_Y) + 676.0f, 720.0f,
                                126.0f},
                               ctx.rtl);
        frame.text(story_r, card.overview, 30.0f, Weight::Normal, paint::Ink::white(85), 3,
                   Align::Start, VAlign::Top, true, ctx.rtl, Role::Body, card_index);
    }

    // Watch button at bottom-right inside card (`Door.kt:190`).
    Rect watch_r{card_x + static_cast<float>(D::CARD_WIDE) - kInset - kAskW,
                 static_cast<float>(D::CARD_Y) + 720.0f, kAskW, kAskH};
    drawAskButton(frame, watch_r, word(ctx, "door.watch"), current && focused, paint::Ink::JOIN,
                  kWhite, ctx.rtl, card_index);

    frame.popClip();

    // 3 px pale blue card border (`Door.kt:157`).
    frame.strokeRect(screen_card, panel_r, kCardEdge, static_cast<float>(D::EDGE), Role::None,
                     card_index);

    if (alpha < 0.999f) frame.popOpacity();
}

} // namespace

void buildDoorLanding(Frame &frame, const DoorLandingView &view, const Context &ctx) {
    using Stop = streams::door::Stop;
    namespace D = paint::Door;

    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);

    // Top-left violet corner glow (`Door.kt:101-110`), mirrored in RTL.
    const GradientStop glow_stops[5] = {
        {0.0f, kGlowViolet},
        {0.25f, paint::Ink::dim(kGlowViolet, 65)},
        {0.50f, paint::Ink::dim(kGlowViolet, 35)},
        {0.75f, paint::Ink::dim(kGlowViolet, 13)},
        {1.0f, 0u},
    };
    float gx0 = ctx.rtl ? 1.0f : 0.0f;
    float gx1 = ctx.rtl ? (1.0f - 219.0f / 1920.0f) : (219.0f / 1920.0f);
    frame.linearGradient(CanvasRect, 0.0f, gx0, 0.0f, gx1, 530.0f / 1080.0f, glow_stops, 5,
                         Role::Scrim);

    if (view.landing == nullptr) return;
    const auto &landing = *view.landing;
    Stop at = landing.at();
    int page = landing.page();

    // Top bar: brand lockup before `raised`, or Home + Trending tab + Top Sign In once `raised`.
    constexpr float edge = static_cast<float>(paint::Corner::PAGE_EDGE);
    if (!landing.raised()) {
        float ly = kRowMid - kLockupHigh * 0.5f;
        Rect mark_r = mirrorX({edge, ly, kLockupHigh, kLockupHigh}, ctx.rtl);
        Span mark_url =
            ctx.server.empty() ? Span{} : frame.internJoin(ctx.server, "/mark.svg");
        frame.pictureSpan(mark_r, mark_url, Crop::Contain, 0.0f, 1.0f, 0u, Role::BrandMark);
        std::string_view brand = ctx.brand.empty() ? streams::paint::brand::name : ctx.brand;
        Rect word_r = mirrorX({edge + kLockupHigh + 14.0f, ly, 360.0f, kLockupHigh}, ctx.rtl);
        frame.text(word_r, brand, 44.0f, Weight::ExtraBold, kWhite, 1, Align::Start, VAlign::Center,
                   false, ctx.rtl, Role::BrandMark);
    } else {
        float ry = kRowMid - kRowHigh * 0.5f;
        bool home_on = (at == Stop::Home);
        Rect home_r = mirrorX({edge, ry, kRowHigh, kRowHigh}, ctx.rtl);
        frame.fillRect(home_r, kRowHigh * 0.5f, home_on ? kWhite : paint::Ink::white(12),
                       Role::TopBarItem, 0, home_on);
        Rect hi{home_r.x + (kRowHigh - 34.0f) * 0.5f, home_r.y + (kRowHigh - 34.0f) * 0.5f, 34.0f,
                34.0f};
        frame.icon(hi, IconId::Home, home_on ? paint::Ink::BACK : kWhite, false, Role::Icon, 0);

        if (!landing.cards().empty()) {
            bool tab_on = (at == Stop::Tab);
            std::string_view tab_lbl = word(ctx, "door.trending");
            float tw = measureTextWidth(tab_lbl, 28.0f, Weight::Bold) + 64.0f;
            Rect tab_r = mirrorX({edge + kRowHigh + 16.0f, ry, tw, kRowHigh}, ctx.rtl);
            std::uint32_t tab_bg = tab_on ? kWhite : (page > 0 ? paint::Ink::white(16) : 0u);
            if (tab_bg != 0u) {
                frame.fillRect(tab_r, kRowHigh * 0.5f, tab_bg, Role::TopBarItem, 1, tab_on);
            }
            frame.text(tab_r, tab_lbl, 28.0f, Weight::Bold, tab_on ? paint::Ink::BACK : kWhite, 1,
                       Align::Center, VAlign::Center, true, ctx.rtl,
                       tab_bg != 0u ? Role::None : Role::TopBarItem, 1, false);
        }

        if (page > 0) {
            bool sign_on = (at == Stop::TopSignIn);
            std::string_view sign_lbl = word(ctx, "door.sign_in");
            float sw = std::max(200.0f, measureTextWidth(sign_lbl, 28.0f, Weight::Bold) + 80.0f);
            Rect sign_r =
                mirrorX({static_cast<float>(paint::Ref::W) - edge - sw, ry, sw, kRowHigh}, ctx.rtl);
            if (sign_on) {
                frame.fillRect(sign_r, kRowHigh * 0.5f, kWhite, Role::TopBarItem, 2, true);
            } else {
                frame.strokeRect(sign_r, kRowHigh * 0.5f, paint::Ink::white(50), 3.0f,
                                 Role::TopBarItem, 2, false);
            }
            frame.text(sign_r, sign_lbl, 28.0f, Weight::Bold, sign_on ? paint::Ink::BACK : kWhite,
                       1, Align::Center, VAlign::Center, true, ctx.rtl);
        }
    }

    // Horizontal glide interpolation (`Door.kt:269`, 320ms `Glide`).
    float progress = paint::Glide::at(static_cast<float>(view.move_elapsed_ms) / 320.0f);
    float moved =
        static_cast<float>(view.from_page) + static_cast<float>(page - view.from_page) * progress;

    // Showreel card (card 0).
    {
        float alpha = std::clamp(1.0f - moved, 0.0f, 1.0f);
        float card_x = static_cast<float>(D::CARD_X) - moved * static_cast<float>(D::CARD_STEP);
        Rect logical_card{card_x, static_cast<float>(D::CARD_Y), static_cast<float>(D::CARD_WIDE),
                          static_cast<float>(D::CARD_HIGH)};
        Rect screen_card = mirrorX(logical_card, ctx.rtl);
        if (alpha > 0.01f && screen_card.intersects(CanvasRect)) {
            float panel_r = static_cast<float>(paint::Corner::panel());
            if (alpha < 0.999f) frame.pushOpacity(alpha);

            frame.pushClip(screen_card, panel_r);
            const GradientStop wash_stops[3] = {
                {0.0f, 0xFF2B3A78u},
                {0.7f, 0xFF42549Cu},
                {1.0f, 0xFF141730u},
            };
            frame.linearGradient(screen_card, panel_r, 0.0f, 0.0f, 0.0f, 1.0f, wash_stops, 3,
                                 Role::Card);
            if (!view.showreel_poster.empty()) {
                frame.picture(screen_card, view.showreel_poster, Crop::Cover, 0.0f, 1.0f, 0u,
                              Role::Backdrop, 0);
            }

            // Get Help pill at bottom-left (`Door.kt:412-427`).
            bool help_on = (page == 0 && at == Stop::Help);
            std::string_view help_lbl = word(ctx, "door.help");
            float help_w = measureTextWidth(help_lbl, 24.0f, Weight::Bold) + 48.0f;
            Rect help_r = mirrorX({card_x + kInset - 24.0f,
                                   static_cast<float>(D::CARD_Y) + 732.0f, help_w, 56.0f},
                                  ctx.rtl);
            if (help_on) {
                frame.fillRect(help_r, 28.0f, kWhite, Role::Button, 0, true);
            }
            frame.text(help_r, help_lbl, 24.0f, Weight::Bold,
                       help_on ? paint::Ink::BACK : paint::Ink::white(85), 1, Align::Center,
                       VAlign::Center, true, ctx.rtl, help_on ? Role::None : Role::Button, 0,
                       false);

            // Sign In + Get Started buttons at bottom-right (`Door.kt:428-432`).
            float join_x = card_x + static_cast<float>(D::CARD_WIDE) - kInset - kAskW;
            float sign_x = join_x - 32.0f - kAskW;
            float btn_y = static_cast<float>(D::CARD_Y) + 720.0f;
            drawAskButton(frame, {sign_x, btn_y, kAskW, kAskH}, word(ctx, "door.sign_in"),
                          page == 0 && at == Stop::SignIn, kWhite, paint::Ink::BACK, ctx.rtl, 1);
            drawAskButton(frame, {join_x, btn_y, kAskW, kAskH}, word(ctx, "door.join"),
                          page == 0 && at == Stop::Join, paint::Ink::JOIN, kWhite, ctx.rtl, 2);

            frame.popClip();
            frame.strokeRect(screen_card, panel_r, kCardEdge, static_cast<float>(D::EDGE),
                             Role::None, 0);
            if (alpha < 0.999f) frame.popOpacity();
        }
    }

    // Trending title cards (only page-1..page+1 near viewport; off-screen cards culled).
    int count = static_cast<int>(landing.cards().size());
    for (int i = 0; i < count; ++i) {
        int card_num = i + 1;
        if (card_num < page - 1 || card_num > page + 1) continue;
        float card_x = static_cast<float>(D::CARD_X) +
                       (static_cast<float>(card_num) - moved) * static_cast<float>(D::CARD_STEP);
        float alpha = std::clamp(1.0f - (moved - static_cast<float>(card_num)), 0.0f, 1.0f);

        DoorCardVisual fallback_vis;
        const DoorCardVisual *vis = nullptr;
        if (view.visuals != nullptr && i < static_cast<int>(view.visuals->size())) {
            vis = &(*view.visuals)[static_cast<std::size_t>(i)];
        } else {
            fallback_vis.key = landing.cards()[static_cast<std::size_t>(i)].key;
            fallback_vis.name = landing.cards()[static_cast<std::size_t>(i)].name;
            vis = &fallback_vis;
        }
        drawTitleCard(frame, card_x, alpha, *vis, card_num == page,
                      card_num == page && at == Stop::Watch, ctx, card_num);
    }
}

void buildSignInScene(Frame &frame, const SignInView &view, const Context &ctx) {
    using Way = streams::door::Way;
    using Ask = streams::door::Ask;
    using PhoneState = streams::door::PhoneState;

    // Background wash (`SignIn.kt:48`: vertical Accent@45% to Back).
    const GradientStop wash[2] = {
        {0.0f, paint::Ink::dim(paint::Ink::ACCENT, 45)},
        {0.6f, paint::Ink::BACK},
    };
    frame.linearGradient(CanvasRect, 0.0f, 0.0f, 0.0f, 0.0f, 1.0f, wash, 2, Role::Background);

    // Brand mark at top-right (`SignIn.kt:200`).
    Rect mark_r = mirrorX({static_cast<float>(paint::Ref::W - paint::Corner::PAGE_EDGE - 64), 40.0f,
                           64.0f, 64.0f},
                          ctx.rtl);
    Span mark_url = ctx.server.empty() ? Span{} : frame.internJoin(ctx.server, "/mark.svg");
    frame.pictureSpan(mark_r, mark_url, Crop::Contain, 0.0f, 1.0f, 0u, Role::BrandMark);

    // Centred title `signin.choose` at y=48 (`SignIn.kt:201-207`).
    frame.text({0.0f, 48.0f, static_cast<float>(paint::Ref::W), 56.0f}, word(ctx, "signin.choose"),
               44.0f, Weight::Bold, kWhite, 1, Align::Center, VAlign::Top, true, ctx.rtl,
               Role::Heading);

    if (view.sign_in == nullptr) return;
    const auto &si = *view.sign_in;
    bool on_pills = !si.onKeys();

    // Two mode pills centred at y=118 (`SignIn.kt:53-73`).
    {
        constexpr float pill_w = 240.0f;
        constexpr float pill_h = 54.0f;
        constexpr float pad = 4.0f;
        constexpr float total_w = pill_w * 2.0f + pad * 2.0f;
        constexpr float total_h = pill_h + pad * 2.0f;
        float left_x = (static_cast<float>(paint::Ref::W) - total_w) * 0.5f;
        frame.fillRect({left_x, 118.0f, total_w, total_h}, total_h * 0.5f, paint::Ink::white(16),
                       Role::Card);

        const Way ways[2] = {Way::Phone, Way::Remote};
        const char *keys[2] = {"signin.phone", "signin.remote"};
        for (int i = 0; i < 2; ++i) {
            bool here = (si.way() == ways[i]);
            bool focused = (here && on_pills && !si.retryFocused());
            float px = left_x + pad + static_cast<float>(i) * pill_w;
            Rect r = mirrorInside({left_x, 118.0f, total_w, total_h}, {px, 118.0f + pad, pill_w,
                                                                       pill_h},
                                  ctx.rtl);
            std::uint32_t bg = focused ? kWhite : (here ? paint::Ink::white(30) : 0u);
            if (bg != 0u) {
                frame.fillRect(r, pill_h * 0.5f, bg, Role::Pill, i, focused);
            }
            frame.text(r, word(ctx, keys[i]), 26.0f, Weight::Medium,
                       focused ? paint::Ink::BACK : kWhite, 1, Align::Center, VAlign::Center, true,
                       ctx.rtl, bg != 0u ? Role::None : Role::Pill, i, false);
        }
    }

    if (si.way() == Way::Phone) {
        // Step 1 badge + instructions + URI + QR code (`SignIn.kt:87-116`).
        Rect s1 = mirrorX({170.0f, 214.0f, 52.0f, 52.0f}, ctx.rtl);
        frame.fillRect(s1, 26.0f, paint::Ink::white(20));
        frame.text(s1, "1", 28.0f, Weight::Bold, kWhite, 1, Align::Center, VAlign::Center);

        std::string_view step1_pat = word(ctx, "signin.step1");
        Span step1_span{};
        constexpr std::string_view hole = "{address}";
        std::size_t pos = step1_pat.find(hole);
        if (pos != std::string_view::npos) {
            step1_span = frame.internJoin3(step1_pat.substr(0, pos), si.verificationUri(),
                                           step1_pat.substr(pos + hole.size()));
        } else {
            step1_span = frame.intern(step1_pat);
        }
        frame.textSpan(mirrorX({240.0f, 214.0f, 680.0f, 100.0f}, ctx.rtl), step1_span, 32.0f,
                       Weight::Normal, kWhite, 3, Align::Start, VAlign::Top, true, ctx.rtl,
                       Role::Body);

        if (!si.verificationUri().empty()) {
            frame.text(mirrorX({240.0f, 320.0f, 680.0f, 44.0f}, ctx.rtl), si.verificationUri(),
                       28.0f, Weight::Bold, kWhite, 1, Align::Start, VAlign::Top, true, false,
                       Role::Body);
        }

        std::string_view qr_payload =
            !view.qr_url.empty() ? view.qr_url : std::string_view(si.verificationUri());
        if (!qr_payload.empty()) {
            drawQrPlate(frame, mirrorX({240.0f, 410.0f, 440.0f, 440.0f}, ctx.rtl), qr_payload);
        }

        // Step 2 badge + instructions + giant user code (`SignIn.kt:117-153`).
        Rect s2 = mirrorX({1030.0f, 214.0f, 52.0f, 52.0f}, ctx.rtl);
        frame.fillRect(s2, 26.0f, paint::Ink::white(20));
        frame.text(s2, "2", 28.0f, Weight::Bold, kWhite, 1, Align::Center, VAlign::Center);

        frame.text(mirrorX({1100.0f, 214.0f, 680.0f, 100.0f}, ctx.rtl), word(ctx, "signin.step2"),
                   32.0f, Weight::Normal, kWhite, 2, Align::Start, VAlign::Top, true, ctx.rtl,
                   Role::Body);

        PhoneState st = si.phoneState();
        bool ended = (st == PhoneState::Denied || st == PhoneState::Expired);
        bool show_code = (st == PhoneState::Ready && !si.userCode().empty());

        std::string_view code_text;
        if (st == PhoneState::Off) code_text = word(ctx, "signin.off");
        else if (ended) code_text = !view.notice.empty() ? view.notice : word(ctx, "signin.off");
        else if (show_code) code_text = si.userCode();
        else code_text = word(ctx, "signin.getting");

        frame.text(mirrorX({1100.0f, 410.0f, 760.0f, 110.0f}, ctx.rtl), code_text,
                   show_code ? 88.0f : 36.0f, Weight::ExtraBold, kWhite, 1, Align::Start,
                   VAlign::Top, true, false, Role::Heading);

        if (show_code) {
            std::string_view auto_note = word(ctx, "signin.phone.tv");
            if (!auto_note.empty()) {
                frame.text(mirrorX({1100.0f, 540.0f, 680.0f, 96.0f}, ctx.rtl), auto_note, 28.0f,
                           Weight::Normal, paint::Ink::MUTED, 3, Align::Start, VAlign::Top, true,
                           ctx.rtl, Role::Body);
            }
        } else if (ended) {
            std::string_view retry_lbl = word(ctx, "say.try_again");
            if (retry_lbl.empty()) retry_lbl = word(ctx, "problem.retry");
            if (!retry_lbl.empty()) {
                drawPill(frame, 1100.0f, 520.0f, retry_lbl, true, IconId::None, ctx.rtl,
                         Role::Button, 0);
            }
        }
    } else {
        // Remote way: shared Keyboard at (160, 250) + email/password field at (960, 232..356).
        drawKeyboard(frame, 160.0f, 250.0f, si.keys(), word(ctx, "common.back"),
                     word(ctx, "common.next"), si.onKeys(), ctx.rtl);

        bool is_pw = (si.ask() == Ask::Password);
        std::string_view label = word(ctx, is_pw ? "signin.password" : "signin.email");
        frame.text(mirrorX({960.0f, 232.0f, 800.0f, 36.0f}, ctx.rtl), label, 26.0f, Weight::Medium,
                   paint::Ink::MUTED, 1, Align::Start, VAlign::Top, true, ctx.rtl, Role::Body);

        float field_r = static_cast<float>(paint::Corner::field());
        Rect field_box = mirrorX({960.0f, 280.0f, 800.0f, 76.0f}, ctx.rtl);
        frame.strokeRect(field_box, field_r, paint::Ink::white(50), 2.0f, Role::Card);

        const std::string &typed = si.keys().text();
        Rect text_r{field_box.x + 26.0f, field_box.y, field_box.w - 52.0f, field_box.h};
        if (typed.empty()) {
            frame.text(text_r, label, 32.0f, Weight::Normal, paint::Ink::MUTED, 1, Align::Start,
                       VAlign::Center, true, ctx.rtl, Role::Body);
        } else if (is_pw) {
            // Count UTF-8 code points and emit bullets into arena without allocating std::string.
            std::size_t cp = 0;
            for (unsigned char c : typed) {
                if ((c & 0xC0) != 0x80) ++cp;
            }
            cp = std::min<std::size_t>(cp, 64);
            std::array<char, 64 * 3> dots{};
            for (std::size_t i = 0; i < cp; ++i) {
                dots[i * 3 + 0] = '\xE2';
                dots[i * 3 + 1] = '\x80';
                dots[i * 3 + 2] = '\xA2';
            }
            frame.text(text_r, std::string_view(dots.data(), cp * 3), 32.0f, Weight::Normal,
                       kWhite, 1, Align::Start, VAlign::Center, true, false, Role::Body);
        } else {
            frame.text(text_r, typed, 32.0f, Weight::Normal, kWhite, 1, Align::Start,
                       VAlign::Center, true, false, Role::Body);
        }

        if (!view.notice.empty()) {
            frame.text(mirrorX({960.0f, 380.0f, 800.0f, 44.0f}, ctx.rtl), view.notice, 28.0f,
                       Weight::Normal, paint::Ink::MUTED, 2, Align::Start, VAlign::Top, true,
                       ctx.rtl, Role::Body);
        }
        std::string_view recover = word(ctx, "recover.tv");
        if (!recover.empty()) {
            frame.text(mirrorX({960.0f, 460.0f, 800.0f, 120.0f}, ctx.rtl), recover, 26.0f,
                       Weight::Normal, paint::Ink::MUTED, 4, Align::Start, VAlign::Top, true,
                       ctx.rtl, Role::Body);
        }
    }
}

} // namespace streams::scene
