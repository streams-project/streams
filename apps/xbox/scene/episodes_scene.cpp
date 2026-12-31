#include "episodes_scene.h"

#include <algorithm>
#include <cmath>

#include "parts.h"
#include "title_scene.h"

namespace streams::scene {

void buildEpisodesScene(Frame &frame, const EpisodesSceneView &view, const Context &ctx) {
    namespace E = paint::Episodes;
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);
    if (view.detail == nullptr || view.episodes == nullptr) return;

    const auto &detail = *view.detail;
    const auto &ep_state = *view.episodes;

    // 1. Atmospheric backdrop wash (`Episodes.kt:315-318`).
    if (!detail.backdrop.empty()) {
        frame.picture(CanvasRect, detail.backdrop, Crop::Cover, 0.0f, 1.0f, paint::Ink::BACK,
                      Role::Backdrop);
        frame.fillRect(CanvasRect, 0.0f, paint::Ink::dim(paint::Ink::BACK, 86), Role::Scrim);
    }

    // 2. Left header: logo or 56px title + Facts (`Episodes.kt:320-346`).
    constexpr float edge = static_cast<float>(paint::Corner::PAGE_EDGE);
    float facts_y = 70.0f;
    if (!detail.logo.empty()) {
        Rect lr = mirrorX({edge, 70.0f, 480.0f, 130.0f}, ctx.rtl);
        frame.picture(lr, detail.logo, Crop::Contain, 0.0f, 1.0f, 0u, Role::Logo);
        facts_y = 70.0f + 130.0f + 20.0f;
    } else {
        float name_h = detail.name.size() > 22 ? 128.0f : 68.0f;
        Rect nr = mirrorX({edge, 70.0f, 640.0f, name_h}, ctx.rtl);
        frame.text(nr, detail.name, 56.0f, Weight::ExtraBold, kWhite, 2, Align::Start, VAlign::Top,
                   true, ctx.rtl, Role::Heading);
        facts_y = 70.0f + name_h + 20.0f;
    }
    drawTitleFacts(frame, detail, edge, facts_y, 640.0f, ctx);

    // 3. Season rail at (72, 346, 546, 686) (`Episodes.kt:347-357`).
    const auto &seasons = detail.seasons;
    int chosen = ep_state.chosen();
    int line = ep_state.line();
    bool in_seasons = ep_state.inSeasons();
    int season_focus = in_seasons ? line : chosen;
    int season_scroll = std::max(0, season_focus - 8);
    constexpr float rail_h = static_cast<float>(paint::Ref::H - E::SEASON_Y - 48);

    frame.pushClip(mirrorX({edge, static_cast<float>(E::SEASON_Y),
                            static_cast<float>(E::SEASON_WIDE), rail_h},
                           ctx.rtl),
                   0.0f);

    for (int i = 0; i < static_cast<int>(seasons.size()); ++i) {
        float sy = static_cast<float>(E::SEASON_Y) +
                   static_cast<float>(i - season_scroll) * static_cast<float>(E::SEASON_HIGH);
        if (sy + E::SEASON_HIGH < E::SEASON_Y || sy > paint::Ref::H - 48.0f) continue;

        bool on = in_seasons && (i == line);
        bool is_chosen = (i == chosen);
        std::uint32_t bg = on ? kWhite : (is_chosen ? paint::Ink::white(16) : 0u);
        std::uint32_t fg = on ? paint::Ink::BACK : kWhite;
        Rect pill = mirrorX({edge, sy, static_cast<float>(E::SEASON_WIDE),
                             static_cast<float>(E::SEASON_HIGH)},
                            ctx.rtl);
        if (bg != 0u) {
            frame.fillRect(pill, E::SEASON_HIGH * 0.5f, bg, Role::MenuItem, i, on);
        }

        const auto &s = seasons[static_cast<std::size_t>(i)];
        Span sn = frame.internInt(s.number);
        Span s_lbl = frame.internFill(word(ctx, "title.season.number"), "{n}", frame.view(sn));
        Span cn = frame.internInt(s.episode_count);
        Span c_lbl = frame.internFill(word(ctx, "title.episodes.count"), "{n}", frame.view(cn));
        if (frame.view(c_lbl).empty()) {
            c_lbl = frame.internJoin(frame.view(cn),
                                     s.episode_count == 1 ? " episode" : " episodes");
        }

        Rect left_r = mirrorX({edge + 32.0f, sy, 310.0f, static_cast<float>(E::SEASON_HIGH)},
                              ctx.rtl);
        Rect right_r = mirrorX({edge + E::SEASON_WIDE - 32.0f - 180.0f, sy, 180.0f,
                                static_cast<float>(E::SEASON_HIGH)},
                               ctx.rtl);
        frame.textSpan(left_r, s_lbl, 30.0f, Weight::Normal, fg, 1, Align::Start, VAlign::Center,
                       true, ctx.rtl, bg != 0u ? Role::None : Role::MenuItem, i);
        frame.textSpan(right_r, c_lbl, 24.0f, Weight::Normal, fg, 1, Align::End, VAlign::Center,
                       true, ctx.rtl);
    }
    frame.popClip();

    // 4. Episode cards clipped to y=138..1080 (`Episodes.kt:358-375`).
    const auto &eps = ep_state.episodes();
    int card = ep_state.card();
    float card_r = static_cast<float>(paint::Corner::card());
    frame.pushClip({0.0f, static_cast<float>(E::STILL_Y), static_cast<float>(paint::Ref::W),
                    static_cast<float>(paint::Ref::H - E::STILL_Y)},
                   0.0f);

    int first_ep = std::max(0, card - 1);
    int last_ep = std::min(static_cast<int>(eps.size()) - 1, card + 4);
    for (int i = first_ep; i <= last_ep; ++i) {
        float y = static_cast<float>(E::STILL_Y + (i - card) * E::CARD_STEP);
        if (y + E::STILL_HIGH < E::STILL_Y || y > paint::Ref::H) continue;

        const auto &ep = eps[static_cast<std::size_t>(i)];
        bool on = !in_seasons && (i == card);
        int pct = ep.has_percent ? std::clamp(ep.percent, 0, 100) : 0;

        Rect still_r = mirrorX({static_cast<float>(E::STILL_X), y,
                                static_cast<float>(E::STILL_WIDE),
                                static_cast<float>(E::STILL_HIGH)},
                               ctx.rtl);
        frame.pushClip(still_r, card_r);
        frame.fillRect(still_r, card_r, paint::Ink::RAISED, Role::Tile, i, on);
        if (!ep.still.empty()) {
            frame.picture(still_r, ep.still, Crop::Cover, 0.0f, 1.0f, paint::Ink::RAISED,
                          Role::None, i);
        }
        const GradientStop foot[2] = {{0.5f, 0u}, {1.0f, paint::Ink::black(70)}};
        frame.linearGradient(still_r, 0.0f, 0.0f, 0.0f, 0.0f, 1.0f, foot, 2, Role::Scrim);

        Span ep_num = frame.internInt(ep.number);
        Span ep_lbl = frame.internFill(word(ctx, "title.episode"), "{n}", frame.view(ep_num));
        float lbl_bottom = pct > 0 ? 20.0f : 14.0f;
        Rect lbl_r{still_r.x + 20.0f, still_r.bottom() - lbl_bottom - 32.0f, still_r.w - 40.0f,
                   32.0f};
        frame.textSpan(lbl_r, ep_lbl, 24.0f, Weight::Medium, kWhite, 1, Align::Start,
                       VAlign::Bottom, true, ctx.rtl);

        if (pct > 0) {
            constexpr float ph = 6.0f;
            frame.fillRect({still_r.x, still_r.bottom() - ph, still_r.w, ph}, 0.0f,
                           paint::Ink::white(28), Role::ProgressTrack);
            float fw = std::max(12.0f, std::round(still_r.w * static_cast<float>(pct) / 100.0f));
            frame.fillRect({still_r.x, still_r.bottom() - ph, fw, ph}, 0.0f, paint::Ink::ACCENT,
                           Role::ProgressFill);
        }
        frame.popClip();

        if (on) {
            frame.strokeRect(still_r, card_r, kWhite, 4.0f, Role::FocusRing, i, true);
        }

        // Episode title, overview, and runtime (`Episodes.kt:107-120`).
        float wx = static_cast<float>(E::WORDS_X);
        float ww = static_cast<float>(E::WORDS_WIDE);
        float wy = y + 44.0f;
        frame.text(mirrorX({wx, wy, ww, 38.0f}, ctx.rtl), ep.name, 30.0f, Weight::Bold, kWhite, 1,
                   Align::Start, VAlign::Top, true, ctx.rtl, Role::Heading, i);
        wy += 46.0f;
        if (!ep.overview.empty()) {
            float est_w = measureTextWidth(ep.overview, 24.0f, Weight::Normal);
            int lines = std::clamp(static_cast<int>(std::ceil(est_w / ww)), 1, 3);
            float oh = static_cast<float>(lines * 32 + 4);
            frame.text(mirrorX({wx, wy, ww, oh}, ctx.rtl), ep.overview, 24.0f, Weight::Normal,
                       paint::Ink::white(80), 3, Align::Start, VAlign::Top, true, ctx.rtl,
                       Role::Body, i);
            wy += oh + 8.0f;
        }
        if (ep.runtime_min > 0) {
            Span rm = frame.internInt(ep.runtime_min);
            Span rt = frame.internJoin3("(", frame.view(rm),
                                        ep.runtime_min == 1 ? " minute)" : " minutes)");
            frame.textSpan(mirrorX({wx, wy, ww, 32.0f}, ctx.rtl), rt, 24.0f, Weight::Normal,
                           paint::Ink::MUTED, 1, Align::Start, VAlign::Top, true, ctx.rtl,
                           Role::Body, i);
        }
    }

    frame.popClip();
}

} // namespace streams::scene
