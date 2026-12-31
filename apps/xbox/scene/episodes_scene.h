// Episodes screen scene: full-screen backdrop wash, logo/facts, season rail, and 459x261 episode cards.
//
// Twin of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/title/Episodes.kt`.
// Plain C++20, zero platform headers.
#ifndef STREAMS_XBOX_SCENE_EPISODES_H
#define STREAMS_XBOX_SCENE_EPISODES_H

#include "../surfaces/remote/title.h"
#include "scene.h"

namespace streams::scene {

struct EpisodesSceneView {
    const streams::title::Detail *detail = nullptr;
    const streams::title::Episodes *episodes = nullptr;
};

void buildEpisodesScene(Frame &frame, const EpisodesSceneView &view, const Context &ctx);

} // namespace streams::scene

#endif // STREAMS_XBOX_SCENE_EPISODES_H
