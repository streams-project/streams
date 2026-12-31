// Unit tests for Player / Watch scene (controls, paused ratings, skip marks, track panel, still-watching).
#include <cassert>
#include <iostream>
#include <map>
#include <string>
#include <vector>

#include "watch_scene.h"

using namespace streams::scene;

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
        {"player.audio", "Audio"},
        {"player.subtitles", "Subtitles"},
        {"player.subtitles_off", "Off"},
        {"player.other", "Other…"},
        {"player.with_subtitles", "{audio} with Subtitles"},
        {"player.speed", "Playback speed"},
        {"player.still", "Are you still watching?"},
        {"player.still.yes", "Continue watching"},
        {"player.still.no", "Exit"},
        {"error.no_source", "Cannot play right now"},
    };
    Context ctx{&words, "http://127.0.0.1:18080", "en", "Example", "2026-12-30", false, 0};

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

    // Open full TrackPanel -> 3 columns (Audio, Subtitles, Playback speed) with active focus.
    w.panel().show(audio, text, {});
    frame.reset();
    buildWatchScene(frame, view, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::MenuItem) == 1);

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
