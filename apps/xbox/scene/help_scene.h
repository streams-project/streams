// Help scenes: Get Help (facts, hints, network check, sign-out prompt), Help Centre (topics &
// articles/policies), and scrollable Article/Policy Reader.
//
// Twin of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/help/{GetHelp,HelpPage,HelpText}.kt`.
// Plain C++20, zero platform headers.
#ifndef STREAMS_XBOX_SCENE_HELP_H
#define STREAMS_XBOX_SCENE_HELP_H

#include "../surfaces/remote/help.h"
#include "scene.h"

namespace streams::scene {

struct HelpSceneView {
    const streams::help::GetHelp *help = nullptr;
};

void buildHelpScene(Frame &frame, const HelpSceneView &view, const Context &ctx);

} // namespace streams::scene

#endif // STREAMS_XBOX_SCENE_HELP_H
