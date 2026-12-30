// Profile Gate scenes: Chooser column with feature backdrop, PIN panel, Profile Editor, and Adder.
//
// Twin of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/profiles/`.
// Plain C++20, zero platform headers.
#ifndef STREAMS_XBOX_SCENE_GATE_H
#define STREAMS_XBOX_SCENE_GATE_H

#include <string_view>

#include "../surfaces/remote/gate.h"
#include "scene.h"

namespace streams::scene {

struct GateView {
    const streams::gate::Gate *gate = nullptr;
    // Featured backdrop title for the currently focused profile on `Step::Chooser`.
    const streams::gate::FeatureItem *feature = nullptr;
    // Optional pre-formatted subtitle/genre tag line under the feature title (e.g. "Crime").
    std::string_view feature_tags;
};

void buildGateScene(Frame &frame, const GateView &view, const Context &ctx);

} // namespace streams::scene

#endif // STREAMS_XBOX_SCENE_GATE_H
