#include "watch_scene.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <string>
#include <vector>

#include "parts.h"

namespace streams::scene {

namespace {

namespace W = paint::Watch;

void drawTrackColumn(Frame &frame, Rect col_r, std::string_view head,
                     const std::vector<std::string> &lines, int focus, int kept, bool active,
                     bool rtl) {
    // Column heading + quiet white underline (`TrackPanel.kt`, matching `bf8b549c`).
    frame.text({col_r.x + 24.0f, col_r.y + 4.0f, col_r.w - 48.0f, 44.0f}, head, 34.0f, Weight::Bold,
               active ? kWhite : paint::Ink::white(68), 1, Align::Start, VAlign::Center, true, rtl,
               Role::Heading);
    frame.fillRect({col_r.x, col_r.y + 62.0f, col_r.w, 3.0f}, 1.5f,
                   active ? kWhite : paint::Ink::white(14));

    float list_top = col_r.y + 79.0f;
    float list_h = col_r.bottom() - list_top;
    constexpr float row_h = 64.0f;
    constexpr float row_step = 72.0f;
    int visible_rows = std::max(1, static_cast<int>(list_h / row_step));

    int target = active ? focus : (kept >= 0 ? kept : 0);
    int first = std::max(0, target - visible_rows + 2);
    if (static_cast<int>(lines.size()) <= visible_rows) first = 0;

    frame.pushClip({col_r.x, list_top, col_r.w, list_h}, 0.0f);
    for (int i = first; i < static_cast<int>(lines.size()); ++i) {
        float ry = list_top + 6.0f + static_cast<float>(i - first) * row_step;
        if (ry > col_r.bottom()) break;

        bool on = active && (i == focus);
        bool is_kept = (i == kept);
        Rect pill{col_r.x, ry, col_r.w, row_h};
        if (on) {
            frame.fillRect(pill, row_h * 0.5f, kWhite, Role::MenuItem, i, true);
        } else if (is_kept) {
            frame.fillRect(pill, row_h * 0.5f, paint::Ink::white(14), Role::MenuItem, i, false);
        }

        if (is_kept) {
            frame.icon({col_r.x + 26.0f, ry + (row_h - 24.0f) * 0.5f, 24.0f, 24.0f}, IconId::Check,
                       on ? paint::Ink::BACK : kWhite, false, Role::Icon, i);
        }
        frame.text({col_r.x + 66.0f, ry, col_r.w - 90.0f, row_h}, lines[static_cast<std::size_t>(i)],
                   28.0f, (on || is_kept) ? Weight::Bold : Weight::Normal,
                   on ? paint::Ink::BACK : kWhite, 1, Align::Start, VAlign::Center, true, rtl,
                   (on || is_kept) ? Role::None : Role::MenuItem, i);
    }
    frame.popClip();
}

void drawTrackPanel(Frame &frame, const WatchSceneView &view, const Context &ctx) {
    const auto &w = *view.watch;
    const auto &panel = w.panel();
    const std::vector<streams::watch::Track> empty_tracks;
    const auto &audio_in = view.audio ? *view.audio : empty_tracks;
    const auto &text_in = view.text ? *view.text : empty_tracks;
    auto files = w.effectiveFiles();

    auto sounds = streams::watch::oneOfEach(audio_in);
    auto sub_tracks = streams::watch::linesOf(text_in, files);
    bool has_next_sub = streams::watch::canCycleSubtitleFile(w.play());
    bool allow_speed = !w.live();

    std::vector<std::string> audio_labels;
    int audio_kept = -1;
    for (int i = 0; i < static_cast<int>(sounds.size()); ++i) {
        audio_labels.push_back(streams::watch::nameOf(sounds[static_cast<std::size_t>(i)]));
        if (sounds[static_cast<std::size_t>(i)].playing()) audio_kept = i;
    }

    std::vector<std::string> sub_labels;
    sub_labels.push_back(std::string(word(ctx, "player.subtitles_off")));
    int sub_kept = 0;
    for (int i = 0; i < static_cast<int>(sub_tracks.size()); ++i) {
        sub_labels.push_back(streams::watch::nameOf(sub_tracks[static_cast<std::size_t>(i)]));
        if (sub_tracks[static_cast<std::size_t>(i)].playing()) sub_kept = i + 1;
    }
    if (has_next_sub) {
        sub_labels.push_back(std::string(word(ctx, "player.next_subtitle")));
    }

    std::vector<std::string> speed_labels;
    int speed_kept = 2; // 100%
    int cur_rate = streams::watch::activeRatePercent(w.play());
    for (int i = 0; i < streams::watch::PlaybackRateCount; ++i) {
        int pct = streams::watch::PlaybackRates[i];
        speed_labels.push_back(streams::watch::formatRate(pct));
        if (pct == cur_rate) speed_kept = i;
    }

    // Full-screen 82% black scrim + bounded rounded panel (`TrackPanel.kt:372-386`).
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::black(82), Role::Scrim);
    constexpr float pad_h = static_cast<float>(paint::Corner::PAGE_EDGE); // 72
    constexpr float pad_v = 96.0f;
    Rect box{pad_h, pad_v, static_cast<float>(paint::Ref::W) - pad_h * 2.0f,
             static_cast<float>(paint::Ref::H) - pad_v * 2.0f};
    float panel_r = static_cast<float>(paint::Corner::panel());
    frame.fillRect(box, panel_r, paint::Ink::dim(paint::Ink::PLATE, 96), Role::Dialog);
    frame.strokeRect(box, panel_r, paint::Ink::white(14), 2.0f);

    float ix = box.x + 44.0f;
    float iy = box.y + 36.0f;
    float iw = box.w - 88.0f;
    float ih = box.h - 72.0f;
    constexpr float gap = 36.0f;

    bool has_audio = !audio_labels.empty();
    float w_audio = has_audio ? 0.9f : 0.0f;
    float w_sub = 1.25f;
    float w_speed = allow_speed ? 0.85f : 0.0f;
    int col_count = (has_audio ? 1 : 0) + 1 + (allow_speed ? 1 : 0);
    float avail_w = iw - gap * static_cast<float>(col_count - 1);
    float total_weight = w_audio + w_sub + w_speed;

    float cx = ix;
    if (has_audio) {
        float cw = avail_w * (w_audio / total_weight);
        drawTrackColumn(frame, {cx, iy, cw, ih}, word(ctx, "player.audio"), audio_labels,
                        panel.line(), audio_kept, panel.column() == 0, ctx.rtl);
        cx += cw + gap;
    }
    {
        float cw = avail_w * (w_sub / total_weight);
        drawTrackColumn(frame, {cx, iy, cw, ih}, word(ctx, "player.subtitles"), sub_labels,
                        panel.line(), sub_kept, panel.column() == 1, ctx.rtl);
        cx += cw + gap;
    }
    if (allow_speed) {
        float cw = avail_w * (w_speed / total_weight);
        drawTrackColumn(frame, {cx, iy, cw, ih}, word(ctx, "player.speed"), speed_labels,
                        panel.line(), speed_kept, panel.column() == 2, ctx.rtl);
    }
}

void drawEpisodesPanel(Frame &frame, const WatchSceneView &view, const Context &ctx) {
    const auto &w = *view.watch;
    const auto &play = w.play();
    const auto &detail = *view.episodes_detail;
    const auto &ep_state = *view.episodes;

    // Full-screen 82% black scrim + bounded neutral rounded panel matching `TrackPanel`.
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::black(82), Role::Scrim);
    constexpr float pad_h = static_cast<float>(paint::Corner::PAGE_EDGE); // 72
    constexpr float pad_v = 96.0f;
    Rect box{pad_h, pad_v, static_cast<float>(paint::Ref::W) - pad_h * 2.0f,
             static_cast<float>(paint::Ref::H) - pad_v * 2.0f};
    const float panel_r = static_cast<float>(paint::Corner::panel());
    frame.fillRect(box, panel_r, paint::Ink::dim(paint::Ink::PLATE, 96), Role::Dialog);
    frame.strokeRect(box, panel_r, paint::Ink::white(14), 2.0f);

    const float ix = box.x + 44.0f;
    const float iy = box.y + 36.0f;
    const float iw = box.w - 88.0f;
    const float ih = box.h - 72.0f;
    constexpr float col_gap = 40.0f;
    constexpr float season_w = 430.0f;
    const float ep_x = ix + season_w + col_gap;
    const float ep_w = iw - season_w - col_gap;

    const bool in_seasons = ep_state.inSeasons();

    // Left column: seasons rail with quiet white active heading/underline and pills.
    frame.text({ix + 24.0f, iy + 4.0f, season_w - 48.0f, 44.0f}, word(ctx, "title.episodes"), 34.0f,
               Weight::Bold, in_seasons ? kWhite : paint::Ink::white(68), 1, Align::Start,
               VAlign::Center, true, false, Role::Heading);
    frame.fillRect({ix, iy + 62.0f, season_w, 3.0f}, 1.5f,
                   in_seasons ? kWhite : paint::Ink::white(14));

    const float list_top = iy + 79.0f;
    const float list_h = (iy + ih) - list_top;
    constexpr float row_h = 64.0f;
    constexpr float row_step = 72.0f;
    const int visible_seasons = std::max(1, static_cast<int>(list_h / row_step));
    const auto &seasons = detail.seasons;
    const int s_target = in_seasons ? ep_state.line() : ep_state.chosen();
    int s_first = std::max(0, s_target - visible_seasons + 2);
    if (static_cast<int>(seasons.size()) <= visible_seasons) s_first = 0;

    frame.pushClip({ix, list_top, season_w, list_h}, 0.0f);
    for (int i = s_first; i < static_cast<int>(seasons.size()); ++i) {
        const float ry = list_top + 6.0f + static_cast<float>(i - s_first) * row_step;
        if (ry > iy + ih) break;
        const bool on = in_seasons && (i == ep_state.line());
        const bool chosen = (i == ep_state.chosen());
        Rect pill{ix, ry, season_w, row_h};
        if (on) {
            frame.fillRect(pill, row_h * 0.5f, kWhite, Role::MenuItem, i, true);
        } else if (chosen) {
            frame.fillRect(pill, row_h * 0.5f, paint::Ink::white(14), Role::MenuItem, i, false);
        }
        const std::uint32_t fg = on ? paint::Ink::BACK : kWhite;
        const auto &s = seasons[static_cast<std::size_t>(i)];
        Span sn = frame.internInt(s.number);
        Span s_lbl = frame.internFill(word(ctx, "title.season.number"), "{n}", frame.view(sn));
        Span cn = frame.internInt(s.episode_count);
        Span c_lbl = frame.internFill(word(ctx, "title.episodes.count"), "{n}", frame.view(cn));
        frame.textSpan({ix + 28.0f, ry, 220.0f, row_h}, s_lbl, 28.0f,
                       (on || chosen) ? Weight::Bold : Weight::Normal, fg, 1, Align::Start,
                       VAlign::Center, true, false, (on || chosen) ? Role::None : Role::MenuItem,
                       i);
        if (!frame.view(c_lbl).empty()) {
            frame.textSpan({ix + season_w - 28.0f - 150.0f, ry, 150.0f, row_h}, c_lbl, 22.0f,
                           Weight::Normal, on ? paint::Ink::BACK : paint::Ink::MUTED, 1, Align::End,
                           VAlign::Center, true, false);
        }
    }
    frame.popClip();

    // Right column: active season heading + scrollable episode cards.
    Span active_sn = frame.internInt(ep_state.asking());
    Span ep_head = frame.internFill(word(ctx, "title.season.number"), "{n}", frame.view(active_sn));
    frame.textSpan({ep_x + 12.0f, iy + 4.0f, ep_w - 24.0f, 44.0f}, ep_head, 34.0f, Weight::Bold,
                   !in_seasons ? kWhite : paint::Ink::white(68), 1, Align::Start, VAlign::Center,
                   true, false, Role::Heading);
    frame.fillRect({ep_x, iy + 62.0f, ep_w, 3.0f}, 1.5f,
                   !in_seasons ? kWhite : paint::Ink::white(14));

    const auto &eps = ep_state.episodes();
    const int card = ep_state.card();
    constexpr float still_w = 320.0f;
    constexpr float still_h = 180.0f;
    constexpr float card_step = 204.0f;
    const float card_r = static_cast<float>(paint::Corner::card());

    frame.pushClip({ep_x - 6.0f, list_top, ep_w + 12.0f, list_h}, 0.0f);
    const int first_ep = std::max(0, card - 1);
    const int last_ep = std::min(static_cast<int>(eps.size()) - 1, card + 4);
    for (int i = first_ep; i <= last_ep; ++i) {
        const float cy = list_top + 12.0f + static_cast<float>(i - card) * card_step;
        if (cy + still_h < list_top || cy > iy + ih) continue;
        const auto &ep = eps[static_cast<std::size_t>(i)];
        const bool on = !in_seasons && (i == card);
        const bool playing_now = play.has_episode && play.episode.season == ep_state.holding() &&
                                 play.episode.episode == ep.number;
        const int pct = ep.has_percent ? std::clamp(ep.percent, 0, 100) : 0;

        Rect still_r{ep_x, cy, still_w, still_h};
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
        const float lbl_bottom = pct > 0 ? 18.0f : 12.0f;
        frame.textSpan({still_r.x + 16.0f, still_r.bottom() - lbl_bottom - 30.0f, still_r.w - 32.0f,
                        30.0f},
                       ep_lbl, 22.0f, Weight::Medium, kWhite, 1, Align::Start, VAlign::Bottom, true,
                       false);
        if (pct > 0) {
            constexpr float ph = 6.0f;
            frame.fillRect({still_r.x, still_r.bottom() - ph, still_r.w, ph}, 0.0f,
                           paint::Ink::white(28), Role::ProgressTrack);
            const float fw = std::max(12.0f, std::round(still_r.w * static_cast<float>(pct) / 100.0f));
            frame.fillRect({still_r.x, still_r.bottom() - ph, fw, ph}, 0.0f, kWhite,
                           Role::ProgressFill);
        }
        frame.popClip();

        if (on) {
            frame.strokeRect(still_r, card_r, kWhite, 4.0f, Role::FocusRing, i, true);
        }

        const float wx = ep_x + still_w + 28.0f;
        const float ww = ep_w - still_w - 36.0f;
        float wy = cy + 12.0f;
        float title_x = wx;
        if (playing_now) {
            frame.icon({wx, wy + 5.0f, 24.0f, 24.0f}, IconId::Check, kWhite, false, Role::Icon, i);
            title_x += 34.0f;
        }
        frame.text({title_x, wy, ww - (title_x - wx), 36.0f}, ep.name, 28.0f, Weight::Bold, kWhite,
                   1, Align::Start, VAlign::Top, true, false, Role::Heading, i);
        wy += 42.0f;
        if (!ep.overview.empty()) {
            frame.text({wx, wy, ww, 66.0f}, ep.overview, 22.0f, Weight::Normal,
                       paint::Ink::white(80), 2, Align::Start, VAlign::Top, true, false,
                       Role::Body, i);
            wy += 72.0f;
        }
        if (ep.runtime_min > 0) {
            Span rm = frame.internInt(ep.runtime_min);
            std::string_view pat = word(ctx, ep.runtime_min == 1 ? "title.length.minutes.one"
                                                                 : "title.length.minutes.many");
            Span rt = !pat.empty() ? frame.internFill(pat, "{n}", frame.view(rm))
                                   : frame.internFill(word(ctx, "title.length.minutes"), "{m}",
                                                      frame.view(rm));
            if (!frame.view(rt).empty()) {
                frame.textSpan({wx, wy, ww, 30.0f}, rt, 22.0f, Weight::Normal, paint::Ink::MUTED, 1,
                               Align::Start, VAlign::Top, true, false, Role::Body, i);
            }
        }
    }
    frame.popClip();
}

void drawReportPanel(Frame &frame, const WatchSceneView &view, const Context &ctx) {
    using Stands = streams::watch::ReportPanel::Stands;
    using Trouble = streams::watch::Trouble;
    const auto &report = view.watch->report();

    // Full-screen 82% black scrim + centered neutral dark card matching TV overlays (zero blue).
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::black(82), Role::Scrim);
    constexpr float card_w = 720.0f;
    constexpr float pad_x = 44.0f;
    constexpr float pad_y = 40.0f;
    const bool sent = (report.stands() == Stands::Sent);
    const bool failed = (report.stands() == Stands::Failed);
    const float card_h = sent ? 316.0f : (failed ? 560.0f : 504.0f);
    const float x = (static_cast<float>(paint::Ref::W) - card_w) * 0.5f;
    const float y = (static_cast<float>(paint::Ref::H) - card_h) * 0.5f;
    const Rect box{x, y, card_w, card_h};
    const float panel_r = static_cast<float>(paint::Corner::panel());
    frame.fillRect(box, panel_r, paint::Ink::dim(paint::Ink::PLATE, 96), Role::Dialog);
    frame.strokeRect(box, panel_r, paint::Ink::white(14), 2.0f);

    const float ix = x + pad_x;
    const float iw = card_w - pad_x * 2.0f;
    float cy = y + pad_y;
    frame.text({ix, cy, iw, 48.0f}, word(ctx, "report.problem"), 36.0f, Weight::Bold, kWhite, 1,
               Align::Start, VAlign::Center, true, false, Role::Heading);
    cy += 64.0f;

    if (sent) {
        frame.text({ix, cy, iw, 84.0f}, word(ctx, "report.sent"), 28.0f, Weight::Normal,
                   paint::Ink::white(82), 2, Align::Start, VAlign::Top, true, false, Role::Body);
        cy += 100.0f;
        drawPill(frame, ix, cy, word(ctx, "common.done"), true, IconId::None, false, Role::Button,
                 0);
        return;
    }

    if (failed) {
        frame.text({ix, cy, iw, 44.0f}, word(ctx, "error.try_again"), 24.0f, Weight::Normal,
                   paint::Ink::MUTED, 1, Align::Start, VAlign::Center, true, false, Role::Body);
        cy += 56.0f;
    }

    static constexpr Trouble kTroubles[streams::watch::TroubleCount] = {
        Trouble::Playback, Trouble::Sound, Trouble::Subtitles, Trouble::Other};
    std::array<MenuItem, streams::watch::TroubleCount + 1> items{};
    for (int i = 0; i < streams::watch::TroubleCount; ++i) {
        items[static_cast<std::size_t>(i)] = {word(ctx, streams::watch::troubleKey(kTroubles[i])),
                                              IconId::None};
    }
    items[streams::watch::TroubleCount] = {word(ctx, "common.cancel"), IconId::None};
    const int focus = (report.stands() == Stands::Sending) ? -1 : report.line();
    drawMenu(frame, ix, cy, iw, items.data(), items.size(), focus, -1, false);
}

} // namespace

void buildWatchScene(Frame &frame, const WatchSceneView &view, const Context &ctx) {
    using Reach = streams::watch::Reach;
    using Control = streams::watch::Control;
    using Rate = streams::watch::Rate;

    // Video canvas is pure black (`Watch.kt:552`).
    frame.fillRect(CanvasRect, 0.0f, kBlack, Role::Background);
    if (!view.video_frame.empty()) {
        frame.picture(CanvasRect, view.video_frame, Crop::Cover, 0.0f, 1.0f, kBlack,
                      Role::Backdrop);
    }
    if (view.watch == nullptr) return;
    const auto &w = *view.watch;
    const auto &play = w.play();

    // 1. Failed playback overlay (`Watch.kt:563-578`), plus optional Report a problem pill.
    if (w.failed()) {
        std::string_view err =
            !play.notice.empty() ? std::string_view(play.notice) : word(ctx, "error.no_source");
        frame.text({410.0f, 440.0f, 1100.0f, 96.0f}, err, 40.0f, Weight::Bold, kWhite, 2,
                   Align::Center, VAlign::Center, true, ctx.rtl, Role::Heading);
        std::string_view back_lbl = word(ctx, "player.back");
        std::string_view rep_lbl = w.canReport() ? word(ctx, "report.problem") : std::string_view{};
        if (!back_lbl.empty() && !rep_lbl.empty()) {
            const float bw = measurePillWidth(back_lbl);
            const float rw = measurePillWidth(rep_lbl, IconId::Report);
            const float total = bw + 24.0f + rw;
            const float sx = (static_cast<float>(paint::Ref::W) - total) * 0.5f;
            drawPill(frame, sx, 576.0f, back_lbl, w.failedFocus() == 0, IconId::None, false,
                     Role::Button, 0);
            drawPill(frame, sx + bw + 24.0f, 576.0f, rep_lbl, w.failedFocus() == 1, IconId::Report,
                     false, Role::Button, 1);
        } else if (!back_lbl.empty()) {
            float pw = measurePillWidth(back_lbl);
            drawPill(frame, (static_cast<float>(paint::Ref::W) - pw) * 0.5f, 576.0f, back_lbl, true,
                     IconId::None, false, Role::Button, 0);
        }
        if (w.report().open()) {
            drawReportPanel(frame, view, ctx);
        }
        return;
    }

    const bool episodes_open = (view.episodes != nullptr && view.episodes_detail != nullptr);
    const bool report_open = w.report().open();
    const bool overlay_open = w.panel().open() || episodes_open || report_open;

    // 2. Controls overlay when shown and no panel is open (`Watch.kt:579-620`).
    if (w.shown() && !overlay_open) {
        // 4-stop top & bottom gradient shade (`Watch.kt:112-117`).
        const GradientStop shade[4] = {
            {0.0f, paint::Ink::black(55)},
            {0.3f, 0u},
            {0.6f, 0u},
            {1.0f, paint::Ink::black(70)},
        };
        frame.linearGradient(CanvasRect, 0.0f, 0.0f, 0.0f, 0.0f, 1.0f, shade, 4, Role::Scrim);

        // Top action icons: Back, Restart, Next (`Watch.kt:132-167`).
        auto ctrls = w.controls();
        int top_focus = (w.zone() == Reach::Top) ? w.top() : -1;
        for (int i = 0; i < static_cast<int>(ctrls.size()); ++i) {
            bool on = (i == top_focus);
            float x = static_cast<float>(W::TOP_X + i * W::TOP_STEP);
            Rect cr{x, static_cast<float>(W::TOP_Y), static_cast<float>(W::TOP_SIZE),
                    static_cast<float>(W::TOP_SIZE)};
            if (on) {
                frame.fillRect(cr, W::TOP_SIZE * 0.5f, kWhite, Role::Button, i, true);
            }
            IconId ic = IconId::Back;
            if (ctrls[static_cast<std::size_t>(i)] == Control::Restart) ic = IconId::Restart;
            else if (ctrls[static_cast<std::size_t>(i)] == Control::Next) ic = IconId::Next;
            else if (ctrls[static_cast<std::size_t>(i)] == Control::Episodes) ic = IconId::Episodes;
            else if (ctrls[static_cast<std::size_t>(i)] == Control::Report) ic = IconId::Report;
            frame.icon({x + (W::TOP_SIZE - 46.0f) * 0.5f,
                        static_cast<float>(W::TOP_Y) + (W::TOP_SIZE - 46.0f) * 0.5f, 46.0f, 46.0f},
                       ic, on ? paint::Ink::BACK : kWhite, false,
                       on ? Role::Icon : Role::Button, i);
            if (on) {
                std::string_view ctrl_lbl =
                    word(ctx, streams::watch::controlKey(ctrls[static_cast<std::size_t>(i)]));
                float lbl_w =
                    std::max(252.0f, measureTextWidth(ctrl_lbl, 28.0f, Weight::Normal) + 32.0f);
                float lbl_x =
                    std::max(40.0f, x + static_cast<float>(W::TOP_SIZE) * 0.5f - lbl_w * 0.5f);
                frame.text({lbl_x, 202.0f, lbl_w, 38.0f}, ctrl_lbl, 28.0f, Weight::Normal, kWhite,
                           1, Align::Center, VAlign::Top, false, false);
            }
        }

        // Top-right title name + episode reference (`Watch.kt:582-591`).
        frame.text({900.0f, 96.0f, 1920.0f - 124.0f - 900.0f, 44.0f}, play.name, 34.0f,
                   Weight::Bold, kWhite, 1, Align::End, VAlign::Top, true, false, Role::Heading);
        if (play.has_episode) {
            Span s = frame.internInt(play.episode.season);
            Span e = frame.internInt(play.episode.episode);
            Span p1 = frame.internJoin3("S", frame.view(s), ": E");
            Span ep_lbl = frame.internJoin(frame.view(p1), frame.view(e));
            frame.textSpan({900.0f, 144.0f, 1920.0f - 124.0f - 900.0f, 38.0f}, ep_lbl, 30.0f,
                           Weight::Normal, paint::Ink::white(75), 1, Align::End, VAlign::Top, true,
                           false, Role::Body);
        }

        // Paused extras: title logo + 3 rating pills + hint (`Watch.kt:592-612`).
        if (w.paused()) {
            if (!view.title_logo.empty()) {
                frame.picture({static_cast<float>(W::LOGO_X), 446.0f, 440.0f, 120.0f},
                              view.title_logo, Crop::Contain, 0.0f, 1.0f, 0u, Role::Logo);
            }

            static constexpr Rate kRates[3] = {Rate::Down, Rate::Up, Rate::Love};
            static constexpr IconId kRateIcons[3] = {IconId::ThumbDown, IconId::ThumbUp,
                                                     IconId::Love};
            int rate_focus = (w.zone() == Reach::Rate) ? w.rate() : -1;
            float rx = static_cast<float>(W::LOGO_X);
            for (int i = 0; i < 3; ++i) {
                bool on = (i == rate_focus);
                bool chosen = (w.hasRating() && w.rating() == kRates[i]);
                std::string_view lbl = word(ctx, streams::watch::rateKey(kRates[i]));
                float text_w = measureTextWidth(lbl, 28.0f, Weight::Bold);
                float pw = 22.0f + 34.0f + 12.0f + text_w + 24.0f;
                Rect pr{rx, static_cast<float>(W::RATE_Y), pw, static_cast<float>(W::RATE_HIGH)};
                std::uint32_t bg =
                    on ? kWhite : paint::Ink::white(chosen ? 40 : 20);
                std::uint32_t fg = on ? paint::Ink::BACK : kWhite;
                frame.fillRect(pr, W::RATE_HIGH * 0.5f, bg, Role::Pill, i, on);
                frame.icon({rx + 22.0f, pr.y + (W::RATE_HIGH - 34.0f) * 0.5f, 34.0f, 34.0f},
                           kRateIcons[i], fg, false, Role::Icon, i);
                frame.text({rx + 22.0f + 34.0f + 12.0f, pr.y, text_w,
                            static_cast<float>(W::RATE_HIGH)},
                           lbl, 28.0f, Weight::Bold, fg, 1, Align::Start, VAlign::Center, false,
                           false);
                rx += pw + 22.0f;
            }
            frame.text({static_cast<float>(W::LOGO_X), 694.0f, 1500.0f, 38.0f},
                       word(ctx, "player.hint"), 28.0f, Weight::Normal, kWhite, 1, Align::Start,
                       VAlign::Top, true, false, Role::Body);
        }

        // Transport bar (`Watch.kt:192-265`): Play/Pause circle, clocks, timeline, knob.
        bool bar_on = (w.zone() == Reach::Bar);
        bool live = w.live();
        std::int64_t pos_ms = w.displayedPositionMs();
        std::int64_t len_ms = w.lengthMs();
        float done = (!live && len_ms > 0)
                         ? std::clamp(static_cast<float>(pos_ms) / static_cast<float>(len_ms), 0.0f,
                                      1.0f)
                         : 1.0f;

        Rect play_r{static_cast<float>(W::PLAY_X), static_cast<float>(W::PLAY_Y),
                    static_cast<float>(W::PLAY_SIZE), static_cast<float>(W::PLAY_SIZE)};
        if (bar_on) {
            frame.fillRect(play_r, W::PLAY_SIZE * 0.5f, kWhite, Role::Button, 10, true);
        }
        frame.icon({play_r.x + (W::PLAY_SIZE - 48.0f) * 0.5f,
                    play_r.y + (W::PLAY_SIZE - 48.0f) * 0.5f, 48.0f, 48.0f},
                   w.paused() ? IconId::Play : IconId::Pause, bar_on ? paint::Ink::BACK : kWhite,
                   false, bar_on ? Role::Icon : Role::Button, 10);

        float live_bar_x = 492.0f;
        if (live) {
            std::string live_lbl =
                ctx.words ? w.liveLabel(*ctx.words) : std::string("LIVE");
            float text_w = measureTextWidth(live_lbl, 24.0f, Weight::ExtraBold);
            float chip_w = 36.0f + text_w + 16.0f;
            Rect lr{356.0f, 888.0f, chip_w, 42.0f};
            live_bar_x = std::max(492.0f, lr.right() + 20.0f);
            float cr = static_cast<float>(paint::Corner::chip());
            frame.fillRect(lr, cr, paint::Ink::dim(paint::Ink::JOIN, 25), Role::Badge);
            frame.strokeRect(lr, cr, paint::Ink::JOIN, 2.0f);
            frame.fillRect({lr.x + 14.0f, lr.y + 15.0f, 12.0f, 12.0f}, 6.0f, paint::Ink::JOIN);
            frame.text({lr.x + 36.0f, lr.y, text_w, 42.0f}, live_lbl, 24.0f,
                       Weight::ExtraBold, kWhite, 1, Align::Start, VAlign::Center, false, false);
        } else {
            std::string at_clk = streams::watch::clock(pos_ms);
            frame.text({344.0f, 894.0f, 120.0f, 38.0f}, at_clk, 30.0f, Weight::Normal, kWhite, 1,
                       Align::End, VAlign::Center, false, false, Role::Body);
        }

        float bar_x = live ? live_bar_x : static_cast<float>(W::BAR_X);
        float bar_w = live ? std::max(200.0f, 1528.0f - live_bar_x) : static_cast<float>(W::BAR_WIDE);
        Rect track_r{bar_x, static_cast<float>(W::BAR_Y), bar_w, static_cast<float>(W::BAR_HIGH)};
        frame.fillRect(track_r, 3.0f, live ? paint::Ink::JOIN : paint::Ink::white(40),
                       Role::ProgressTrack);
        if (!live) {
            frame.fillRect({bar_x, static_cast<float>(W::BAR_Y), bar_w * done,
                            static_cast<float>(W::BAR_HIGH)},
                           3.0f, paint::Ink::ACCENT, Role::ProgressFill);
            if (bar_on) {
                float knob_x = std::clamp(bar_x + bar_w * done - 10.0f, bar_x, bar_x + bar_w - 20.0f);
                frame.fillRect({knob_x, 903.0f, 20.0f, 20.0f}, 10.0f, kWhite);
            }
            std::string len_clk = streams::watch::clock(len_ms);
            frame.text({1548.0f, 894.0f, 240.0f, 38.0f}, len_clk, 30.0f, Weight::Normal, kWhite, 1,
                       Align::Start, VAlign::Center, false, false, Role::Body);
        } else if (pos_ms > 0) {
            std::string at_clk = streams::watch::clock(pos_ms);
            frame.text({1548.0f, 894.0f, 240.0f, 38.0f}, at_clk, 30.0f, Weight::Normal, kWhite, 1,
                       Align::Start, VAlign::Center, false, false, Role::Body);
        }

        // Track strip under timeline (`TrackStrip.kt`: x=476, y=958, h=54, gap=14).
        if (ctx.words != nullptr) {
            const std::vector<streams::watch::Track> empty_tracks;
            auto choices = streams::watch::choicesOf(
                view.audio ? *view.audio : empty_tracks, view.text ? *view.text : empty_tracks,
                w.effectiveFiles(), std::string(ctx.language), *ctx.words,
                streams::watch::activeRatePercent(play),
                streams::watch::canCycleSubtitleFile(play));
            if (live) {
                choices.erase(
                    std::remove_if(choices.begin(), choices.end(),
                                   [](const streams::watch::Choice &c) { return c.speed; }),
                    choices.end());
            }
            int strip_focus = (w.zone() == Reach::Tracks) ? w.track() : -1;
            float sx = static_cast<float>(W::BAR_X);
            float max_x = static_cast<float>(paint::Ref::W - paint::Corner::PAGE_EDGE);
            for (int i = 0; i < static_cast<int>(choices.size()); ++i) {
                const auto &ch = choices[static_cast<std::size_t>(i)];
                bool on = (i == strip_focus);
                float text_w = measureTextWidth(ch.word, 24.0f, Weight::Bold);
                float cw = 48.0f + (ch.ticked ? 36.0f : 0.0f) + text_w;
                if (sx + cw > max_x) break;
                Rect pr{sx, static_cast<float>(W::STRIP_Y), cw, static_cast<float>(W::STRIP_HIGH)};
                std::uint32_t fg = on ? paint::Ink::BACK : kWhite;
                frame.fillRect(pr, W::STRIP_HIGH * 0.5f, on ? kWhite : paint::Ink::white(16),
                               Role::Pill, 20 + i, on);
                float tx = sx + 24.0f;
                if (ch.ticked) {
                    frame.icon({tx, pr.y + (W::STRIP_HIGH - 26.0f) * 0.5f, 26.0f, 26.0f},
                               IconId::Check, fg, false, Role::Icon, 20 + i);
                    tx += 36.0f;
                }
                frame.text({tx, pr.y, text_w, static_cast<float>(W::STRIP_HIGH)},
                           ch.word, 24.0f, Weight::Bold, fg, 1, Align::Start, VAlign::Center, false,
                           false);
                sx += cw + 14.0f;
            }
        }
    }

    // 3. Age card, Moment pill (Skip Intro / Skip Recap / Next Episode), and live subtitles.
    if (!overlay_open) {
        std::string age_lbl = w.age();
        if (!age_lbl.empty()) {
            // `Moments.kt:57-68`: 6px Accent bar at (96, 260, h=84) + AgeTicket(38px).
            frame.fillRect({96.0f, 260.0f, 6.0f, 84.0f}, 0.0f, paint::Ink::ACCENT);
            drawAgeTicket(frame, 124.0f, 260.0f + (84.0f - 65.0f) * 0.5f, age_lbl, {}, 38.0f,
                          false);
        }

        auto moment = w.moment();
        if (moment.active() && ctx.words != nullptr) {
            std::string mword = moment.word(*ctx.words);
            if (!mword.empty()) {
                float pw = 80.0f + measureTextWidth(mword, 30.0f, Weight::Bold);
                float px = static_cast<float>(paint::Ref::W) - 124.0f - pw;
                float py = static_cast<float>(paint::Ref::H - moment.bottomRef()) - 72.0f;
                Rect pr{px, py, pw, 72.0f};
                frame.fillRect(pr, 36.0f, moment.on ? kWhite : paint::Ink::white(20), Role::Button,
                               99, moment.on);
                frame.text(pr, mword, 30.0f, Weight::Bold, moment.on ? paint::Ink::BACK : kWhite, 1,
                           Align::Center, VAlign::Center, false, false);
            }
        }

        std::string cue_text = w.cue();
        if (!cue_text.empty()) {
            float fsz = static_cast<float>(view.subtitle_style.font_size_ref);
            float lift = w.wordsLift() * static_cast<float>(paint::Ref::H);
            float sub_y = static_cast<float>(paint::Ref::H) - 120.0f - lift;
            float tw = std::min(1500.0f, measureTextWidth(cue_text, fsz, Weight::Bold) + 48.0f);
            float th = fsz * 1.6f;
            Rect sr{(static_cast<float>(paint::Ref::W) - tw) * 0.5f, sub_y - th, tw, th};
            if ((view.subtitle_style.background_argb >> 24) != 0) {
                frame.fillRect(sr, static_cast<float>(paint::Corner::chip()),
                               view.subtitle_style.background_argb);
            }
            frame.text(sr, cue_text, fsz, Weight::Bold, view.subtitle_style.color_argb, 3,
                       Align::Center, VAlign::Center, true, ctx.rtl, Role::Subtitle);
        }
    }

    // 4. Full three-column TrackPanel (`TrackPanel.kt`), in-player Episodes, or Report panel.
    if (w.panel().open()) {
        drawTrackPanel(frame, view, ctx);
    } else if (episodes_open) {
        drawEpisodesPanel(frame, view, ctx);
    } else if (report_open) {
        drawReportPanel(frame, view, ctx);
    }

    // 5. "Are you still watching?" modal (`Moments.kt:71-81`).
    if (w.asking()) {
        frame.fillRect(CanvasRect, 0.0f, paint::Ink::black(80), Role::Scrim);
        frame.text({260.0f, 410.0f, 1400.0f, 72.0f}, word(ctx, "player.still"), 56.0f, Weight::Bold,
                   kWhite, 1, Align::Center, VAlign::Top, true, ctx.rtl, Role::Heading);
        std::string_view y_lbl = word(ctx, "player.still.yes");
        std::string_view n_lbl = word(ctx, "player.still.no");
        float yw = measurePillWidth(y_lbl);
        float nw = measurePillWidth(n_lbl);
        float total = yw + 24.0f + nw;
        float sx = (static_cast<float>(paint::Ref::W) - total) * 0.5f;
        drawPill(frame, sx, 526.0f, y_lbl, w.stay() == 0, IconId::None, false, Role::Button, 0);
        drawPill(frame, sx + yw + 24.0f, 526.0f, n_lbl, w.stay() == 1, IconId::None, false,
                 Role::Button, 1);
    }
}

} // namespace streams::scene
