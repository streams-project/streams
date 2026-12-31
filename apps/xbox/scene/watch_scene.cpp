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
    // Column heading + accent underline (`TrackPanel.kt:219-256`).
    frame.text({col_r.x + 24.0f, col_r.y + 4.0f, col_r.w - 48.0f, 44.0f}, head, 34.0f, Weight::Bold,
               active ? kWhite : paint::Ink::white(68), 1, Align::Start, VAlign::Center, true, rtl,
               Role::Heading);
    frame.fillRect({col_r.x, col_r.y + 62.0f, col_r.w, 3.0f}, 1.5f,
                   active ? paint::Ink::ACCENT : paint::Ink::white(14));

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
            frame.fillRect(pill, row_h * 0.5f, paint::Ink::dim(paint::Ink::ACCENT, 22),
                           Role::MenuItem, i, false);
            frame.strokeRect(pill, row_h * 0.5f, paint::Ink::dim(paint::Ink::ACCENT, 55), 2.0f);
        }

        if (is_kept) {
            frame.icon({col_r.x + 26.0f, ry + (row_h - 24.0f) * 0.5f, 24.0f, 24.0f}, IconId::Check,
                       on ? paint::Ink::BACK : paint::Ink::ACCENT, false, Role::Icon, i);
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

    // 1. Failed playback overlay (`Watch.kt:563-578`).
    if (w.failed()) {
        std::string_view err =
            !play.notice.empty() ? std::string_view(play.notice) : word(ctx, "error.no_source");
        frame.text({410.0f, 440.0f, 1100.0f, 96.0f}, err, 40.0f, Weight::Bold, kWhite, 2,
                   Align::Center, VAlign::Center, true, ctx.rtl, Role::Heading);
        std::string_view back_lbl = word(ctx, "player.back");
        if (!back_lbl.empty()) {
            float pw = measurePillWidth(back_lbl);
            drawPill(frame, (static_cast<float>(paint::Ref::W) - pw) * 0.5f, 576.0f, back_lbl, true,
                     IconId::None, false, Role::Button, 0);
        }
        return;
    }

    // 2. Controls overlay when shown and track panel is closed (`Watch.kt:579-620`).
    if (w.shown() && !w.panel().open()) {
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
    if (!w.panel().open()) {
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

    // 4. Full three-column TrackPanel (`TrackPanel.kt`).
    if (w.panel().open()) {
        drawTrackPanel(frame, view, ctx);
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
