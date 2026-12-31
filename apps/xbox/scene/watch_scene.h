// Player / Watch screen scene: controls overlay, top icons, age card, logo while paused, rating
// pills, transport bar, TimeWindow skip marks, still-watching prompt, track strip, and track panel.
//
// Twin of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/watch/{Watch,Moments,TrackStrip,TrackPanel}.kt`.
// Plain C++20, zero platform headers. Always LTR per `Watch.kt:452`.
#ifndef STREAMS_XBOX_SCENE_WATCH_H
#define STREAMS_XBOX_SCENE_WATCH_H

#include <string_view>
#include <vector>

#include "../surfaces/remote/settings.h"
#include "../surfaces/remote/title.h"
#include "../surfaces/remote/watch.h"
#include "scene.h"

namespace streams::scene {

struct WatchSceneView {
    const streams::watch::Watch *watch = nullptr;
    const std::vector<streams::watch::Track> *audio = nullptr;
    const std::vector<streams::watch::Track> *text = nullptr;
    std::string_view title_logo;
    // Optional preview still/backdrop when no live video surface is underneath.
    std::string_view video_frame;
    streams::settings::SubtitlePreviewSpec subtitle_style{};
    // Optional in-player Episodes picker overlay for series playback.
    const streams::title::Detail *episodes_detail = nullptr;
    const streams::title::Episodes *episodes = nullptr;
};

void buildWatchScene(Frame &frame, const WatchSceneView &view, const Context &ctx);

} // namespace streams::scene

#endif // STREAMS_XBOX_SCENE_WATCH_H
