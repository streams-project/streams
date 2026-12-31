// Search screen scene: TopBar, 7-across LetterGrid, Genres rail, suggestion chips, and 4-across results.
//
// Twin of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/search/{Search,LetterGrid}.kt`.
// Plain C++20, zero platform headers.
#ifndef STREAMS_XBOX_SCENE_SEARCH_H
#define STREAMS_XBOX_SCENE_SEARCH_H

#include "../surfaces/remote/search.h"
#include "scene.h"

namespace streams::scene {

struct SearchSceneView {
    const streams::search::Search *search = nullptr;
    // TopBar profile info (optional; if null, uses `search->hasWho()` / `search->tabs()`).
    const streams::place::Feed::Who *who = nullptr;
};

void buildSearchScene(Frame &frame, const SearchSceneView &view, const Context &ctx);

} // namespace streams::scene

#endif // STREAMS_XBOX_SCENE_SEARCH_H
