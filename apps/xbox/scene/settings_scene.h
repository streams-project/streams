// Settings screen scene: 7-section left rail, boxless right pane, subtitle preview, language grid,
// confirm prompts, and step-up password confirmation.
//
// Twin of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/settings/{Settings,SettingsRows}.kt`.
// Plain C++20, zero platform headers.
#ifndef STREAMS_XBOX_SCENE_SETTINGS_H
#define STREAMS_XBOX_SCENE_SETTINGS_H

#include "../surfaces/remote/settings.h"
#include "scene.h"

namespace streams::scene {

struct SettingsSceneView {
    const streams::settings::Settings *settings = nullptr;
};

void buildSettingsScene(Frame &frame, const SettingsSceneView &view, const Context &ctx);

} // namespace streams::scene

#endif // STREAMS_XBOX_SCENE_SETTINGS_H
