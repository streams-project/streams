// Unit tests for Player / Watch scene (controls, paused ratings, skip marks, track panel, still-watching).
#include <cassert>
#include <iostream>
#include <map>
#include <string>
#include <string_view>
#include <vector>

#include "watch_scene.h"

using namespace streams::scene;

namespace {

// Verifies every Pill and moment/action Button in a Watch frame is wide enough for its words,
// never sets ellipsis on pill text, stays within the 1920x1080 canvas, and does not overlap any
// sibling pill on the same row.
void assertWatchPillsUncut(const Frame &frame) {
    const auto &cmds = frame.commands();
    std::vector<Rect> pills;
    for (std::size_t i = 0; i < cmds.size(); ++i) {
        const auto &c = cmds[i];
        if (c.kind == Kind::FillRect && (c.role == Role::Pill || c.role == Role::Button ||
                                         c.role == Role::Badge)) {
            assert(c.rect.inside(CanvasRect));
            if (c.role == Role::Pill) {
                for (const Rect &prev : pills) {
                    assert(!c.rect.intersects(prev));
                }
                pills.push_back(c.rect);
            }
            // Look ahead for the paired text command drawn inside this pill/button/badge.
            for (std::size_t j = i + 1; j < cmds.size() && j <= i + 4; ++j) {
                if (cmds[j].kind == Kind::FillRect &&
                    (cmds[j].role == Role::Pill || cmds[j].role == Role::Button ||
                     cmds[j].role == Role::Badge)) {
                    break;
                }
                if (cmds[j].kind == Kind::Text && cmds[j].rect.intersects(c.rect)) {
                    const std::string_view txt = frame.view(cmds[j].span);
                    const float needed =
                        measureTextWidth(txt, cmds[j].font_size, cmds[j].weight);
                    assert(!cmds[j].ellipsis);
                    assert(cmds[j].rect.w + 0.5f >= needed);
                    assert(c.rect.w >= needed);
                    assert(cmds[j].rect.inside(c.rect));
                }
            }
        }
    }
}

void runWatchWordCheck(const streams::watch::Words &words, std::string_view lang,
                       std::string_view expected_speed_pill, std::string_view expected_skip,
                       std::string_view expected_live) {
    Context ctx{&words, "http://127.0.0.1:18080", lang, "Example", "2026-12-30", false, 0};

    streams::watch::Play play;
    play.title = "mv:breakwater";
    play.name = "Signal at Breakwater";
    play.state = streams::watch::State::Paused;
    play.windows = {
        {"age_card", 0, 10000, false, 0, "15+"},
        {"intro", 1200000, 1300000, true, 1300000, ""},
    };

    streams::watch::Watch w(play);
    w.tick(1240000, 5400000);
    std::vector<streams::watch::Track> audio = {{"a1", "English", "en", true, false}};
    std::vector<streams::watch::Track> text = {{"t1", "English", "en", true, false}};
    w.tracks(audio, text, {}, std::string(lang));

    // Paused overlay: rating pills, TrackStrip (including Playback speed), and Skip Intro moment.
    Frame frame;
    WatchSceneView view{&w, &audio, &text, {}, {}, {34, kWhite, 0u}};
    buildWatchScene(frame, view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assertWatchPillsUncut(frame);

    bool saw_speed = false;
    bool saw_skip = false;
    for (const auto &c : frame.commands()) {
        if (c.kind == Kind::Text) {
            auto t = frame.view(c.span);
            if (t == expected_speed_pill) saw_speed = true;
            if (t == expected_skip) saw_skip = true;
        }
    }
    assert(saw_speed && saw_skip);

    // Live broadcast: LIVE badge (`has_clock_ && length_ms <= 0`) must fit its words and never
    // overlap the progress track.
    streams::watch::Play live_play = play;
    live_play.state = streams::watch::State::Playing;
    streams::watch::Watch w_live(live_play);
    w_live.tick(120000, 0);
    assert(w_live.live());
    frame.reset();
    WatchSceneView live_view{&w_live, &audio, &text, {}, {}, {34, kWhite, 0u}};
    buildWatchScene(frame, live_view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assertWatchPillsUncut(frame);
    Rect live_badge{};
    Rect track_rect{};
    bool saw_live = false;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::Badge && c.kind == Kind::FillRect) live_badge = c.rect;
        if (c.role == Role::ProgressTrack) track_rect = c.rect;
        if (c.kind == Kind::Text && frame.view(c.span) == expected_live) saw_live = true;
    }
    assert(saw_live && !live_badge.intersects(track_rect));

    // Still-watching modal pills.
    streams::watch::Play still_play = play;
    still_play.still_asking = true;
    streams::watch::Watch w_still(still_play);
    frame.reset();
    WatchSceneView still_view{&w_still, &audio, &text, {}, {}, {34, kWhite, 0u}};
    buildWatchScene(frame, still_view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assertWatchPillsUncut(frame);

    // Failed playback Back pill.
    streams::watch::Play fail_play = play;
    fail_play.state = streams::watch::State::Failed;
    streams::watch::Watch w_fail(fail_play);
    frame.reset();
    WatchSceneView fail_view{&w_fail, &audio, &text, {}, {}, {34, kWhite, 0u}};
    buildWatchScene(frame, fail_view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assertWatchPillsUncut(frame);
}

} // namespace

int main() {
    streams::watch::Words words = {
        {"player.back", "Back"},
        {"player.restart", "Start over"},
        {"player.next", "Next episode"},
        {"player.down", "Not for me"},
        {"player.up", "I like this"},
        {"player.love", "Love this!"},
        {"player.hint", "Enjoying this? Rating helps us know if we should recommend more like this."},
        {"player.skip_intro", "Skip Intro"},
        {"player.skip_recap", "Skip Recap"},
        {"player.live", "LIVE"},
        {"player.audio", "Audio"},
        {"player.subtitles", "Subtitles"},
        {"player.subtitles_off", "Off"},
        {"player.other", "Other…"},
        {"player.with_subtitles", "{audio} with Subtitles"},
        {"player.speed", "Playback speed"},
        {"player.still", "Are you still watching?"},
        {"player.still.yes", "Continue watching"},
        {"player.still.no", "Exit"},
        {"title.episodes", "Episodes"},
        {"title.season.number", "Season {n}"},
        {"title.episodes.count", "{n} episodes"},
        {"title.episode", "Episode {n}"},
        {"title.length.minutes.one", "{n} minute"},
        {"title.length.minutes.many", "{n} minutes"},
        {"report.problem", "Report a problem"},
        {"report.sent", "Thanks — your report has been sent."},
        {"settings.playback", "Playback"},
        {"common.cancel", "Cancel"},
        {"common.done", "Done"},
        {"error.try_again", "Busy right now. Try again in a moment."},
        {"error.no_source", "Cannot play right now"},
    };
    Context ctx{&words, "http://127.0.0.1:18080", "en", "Example", "2026-12-30", false, 0};

    // English pill sizing check across all Watch states.
    runWatchWordCheck(words, "en", "Playback speed 1.0x", "Skip Intro", "LIVE");

    // Longest translations from `strings/*.json` across all 18 languages:
    // ru (`player.speed`, `player.skip_intro`), tr (`player.down`), de (`player.love`),
    // hi (`player.up`), es (`player.live`), pt (`player.still.yes`, `player.still.no`),
    // nl (`player.restart`), sv (`player.back`, `player.other`), it (`player.next`).
    streams::watch::Words longest_words = {
        {"player.back", "Tillbaka"},
        {"player.restart", "Opnieuw beginnen"},
        {"player.next", "Episodio successivo"},
        {"player.down", "Bana Göre Değil"},
        {"player.up", "मुझे पसंद है"},
        {"player.love", "Gefällt mir sehr!"},
        {"player.hint", "पसंद आ रहा है? रेटिंग देने से हमें पता चलता है कि ऐसे और टाइटल सुझाएँ या नहीं।"},
        {"player.skip_intro", "Пропустить заставку"},
        {"player.skip_recap", "رد کردن مرور قسمت قبل"},
        {"player.live", "EN DIRECTO"},
        {"player.audio", "Озвучка"},
        {"player.subtitles", "Ondertiteling"},
        {"player.subtitles_off", "Desactivados"},
        {"player.other", "Annat…"},
        {"player.with_subtitles", "{audio}, सबटाइटल के साथ"},
        {"player.speed", "Скорость воспроизведения"},
        {"player.still", "क्या आप अब भी देख रहे हैं?"},
        {"player.still.yes", "Continuar assistindo"},
        {"player.still.no", "Parar por aqui"},
        {"error.no_source", "No se puede reproducir este título en este momento."},
    };
    runWatchWordCheck(longest_words, "ru", "Скорость воспроизведения 1.0x",
                      "Пропустить заставку", "EN DIRECTO");

    streams::watch::Play play;
    play.title = "mv:breakwater";
    play.name = "Signal at Breakwater";
    play.state = streams::watch::State::Paused;
    play.windows = {
        {"age_card", 0, 10000, false, 0, "15+"},
        {"intro", 1200000, 1300000, true, 1300000, ""},
    };

    streams::watch::Watch w(play);
    w.tick(1240000, 5400000); // 20:40 / 1:30:00 (inside intro window!)
    std::vector<streams::watch::Track> audio = {{"a1", "English", "en", true, false}};
    std::vector<streams::watch::Track> text = {{"t1", "English", "en", true, false}};
    w.tracks(audio, text, {}, "en");

    Frame frame;
    WatchSceneView view{&w, &audio, &text, {}, {}, {34, kWhite, 0u}};
    buildWatchScene(frame, view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    // Play/Pause button focused, Skip Intro pill emitted, rating pills emitted, clocks emitted!
    bool saw_skip = false;
    bool saw_clock = false;
    bool saw_rate = false;
    for (const auto &c : frame.commands()) {
        if (c.kind == Kind::Text) {
            auto t = frame.view(c.span);
            if (t == "Skip Intro") saw_skip = true;
            if (t == "20:40") saw_clock = true;
            if (t == "Love this!") saw_rate = true;
        }
    }
    assert(saw_skip && saw_clock && saw_rate);

    // Open full TrackPanel -> 3 columns (Audio, Subtitles, Playback speed) with active focus,
    // and verify the chosen sound/subtitle/speed rows are marked in white (never blue accent,
    // matching Android TV `TrackPanel.kt` `bf8b549c`).
    w.panel().show(audio, text, {});
    frame.reset();
    buildWatchScene(frame, view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::MenuItem) == 1);
    {
        auto isBlueAccent = [](std::uint32_t argb) {
            const int r = static_cast<int>((argb >> 16) & 0xFFu);
            const int b = static_cast<int>(argb & 0xFFu);
            const int a = static_cast<int>((argb >> 24) & 0xFFu);
            return a > 0 && (b - r) > 24;
        };
        bool found_panel = false;
        bool saw_white_kept_row = false;
        bool saw_white_check = false;
        for (const auto &c : frame.commands()) {
            if (c.role == Role::Dialog) found_panel = true;
            if (!found_panel) continue;
            // Inside TrackPanel (from Dialog onward), zero blue accent fills, strokes, or icons.
            assert(!isBlueAccent(c.color));
            if (c.role == Role::MenuItem && !c.focused && c.kind == Kind::FillRect &&
                c.color == streams::paint::Ink::white(14)) {
                saw_white_kept_row = true;
            }
            if (c.kind == Kind::Icon && c.icon == IconId::Check && c.color == kWhite) {
                saw_white_check = true;
            }
        }
        assert(found_panel && saw_white_kept_row && saw_white_check);
    }

    // In-player Episodes panel: bounded neutral Dialog with season rail, episode cards,
    // runtime, and zero blue accent fills/strokes/icons.
    {
        streams::title::Detail detail;
        detail.key = "tv:20";
        detail.name = "Star Show";
        detail.seasons = {{1, 2}};
        streams::title::Episodes ep_state(detail);
        ep_state.arrived(1, {
            {1, "Pilot", {}, "Opening chapter.", true, 50, 48},
            {2, "Orbit", {}, "Second chapter.", false, 0, 51},
        });
        play.has_episode = true;
        play.episode = {1, 1};
        w.arrived(play);
        w.panel().close();
        frame.reset();
        WatchSceneView ep_view{&w, &audio, &text, {}, {}, {34, kWhite, 0u}, &detail, &ep_state};
        buildWatchScene(frame, ep_view, ctx);
        assert(clipsAndOpacityBalanced(frame));
        auto isBlueAccent = [](std::uint32_t argb) {
            const int r = static_cast<int>((argb >> 16) & 0xFFu);
            const int b = static_cast<int>(argb & 0xFFu);
            const int a = static_cast<int>((argb >> 24) & 0xFFu);
            return a > 0 && (b - r) > 24;
        };
        bool found_dialog = false;
        bool saw_pilot = false;
        bool saw_orbit = false;
        bool saw_runtime = false;
        bool saw_focus_ring = false;
        for (const auto &c : frame.commands()) {
            if (c.role == Role::Dialog) found_dialog = true;
            if (found_dialog) assert(!isBlueAccent(c.color));
            if (c.role == Role::FocusRing && c.focused) saw_focus_ring = true;
            if (c.kind == Kind::Text) {
                auto txt = frame.view(c.span);
                if (txt == "Pilot") saw_pilot = true;
                if (txt == "Orbit") saw_orbit = true;
                if (txt == "48 minutes") saw_runtime = true;
            }
        }
        assert(found_dialog && saw_pilot && saw_orbit && saw_runtime && saw_focus_ring);
    }

    // In-player Report a problem dialog (Asking -> Sent, zero blue accent).
    {
        w.setCanReport(true);
        w.report().show();
        frame.reset();
        buildWatchScene(frame, view, ctx);
        assert(clipsAndOpacityBalanced(frame));
        auto isBlueAccent = [](std::uint32_t argb) {
            const int r = static_cast<int>((argb >> 16) & 0xFFu);
            const int b = static_cast<int>(argb & 0xFFu);
            const int a = static_cast<int>((argb >> 24) & 0xFFu);
            return a > 0 && (b - r) > 24;
        };
        bool found_dialog = false;
        bool saw_head = false;
        bool saw_playback = false;
        bool saw_cancel = false;
        for (const auto &c : frame.commands()) {
            if (c.role == Role::Dialog) found_dialog = true;
            if (found_dialog) assert(!isBlueAccent(c.color));
            if (c.kind == Kind::Text) {
                auto txt = frame.view(c.span);
                if (txt == "Report a problem") saw_head = true;
                if (txt == "Playback") saw_playback = true;
                if (txt == "Cancel") saw_cancel = true;
            }
        }
        assert(found_dialog && saw_head && saw_playback && saw_cancel);

        w.report().press(streams::remote::Word::Ok);
        w.report().answered(true);
        frame.reset();
        buildWatchScene(frame, view, ctx);
        assert(clipsAndOpacityBalanced(frame));
        bool saw_sent = false;
        bool saw_done = false;
        for (const auto &c : frame.commands()) {
            if (c.kind == Kind::Text) {
                auto txt = frame.view(c.span);
                if (txt == "Thanks — your report has been sent.") saw_sent = true;
                if (txt == "Done") saw_done = true;
            }
        }
        assert(saw_sent && saw_done);
        w.report().close();
        w.setCanReport(false);
    }

    // Still watching modal.
    w.panel().close();
    play.still_asking = true;
    w.arrived(play);
    frame.reset();
    buildWatchScene(frame, view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    bool saw_still = false;
    for (const auto &c : frame.commands()) {
        if (c.kind == Kind::Text && frame.view(c.span) == "Are you still watching?") saw_still = true;
    }
    assert(saw_still);

    std::cout << "  watch controls, skip marks, ratings, track panel, still-watching ok\n";
    std::cout << "watch_scene_test passed\n";
    return 0;
}
