// Browse scenes: Home / Films / Series / New / My List with TopBar, Billboard/Hero, Open Row,
// Top 10 ranked numerals, Continue Watching progress bars, Next peeking row, and Profile Menu overlay.
//
// Twin of `apps/android/surfaces/tv/src/main/java/streams/tv/browse/{BrowseView,HeroView,Cards,RowsView}.java`
// and `profiles/ProfileMenu.kt`. Plain C++20, zero platform headers.
#ifndef STREAMS_XBOX_SCENE_BROWSE_H
#define STREAMS_XBOX_SCENE_BROWSE_H

#include <cstdint>
#include <string>
#include <string_view>

#include "../surfaces/remote/gate.h"
#include "../surfaces/remote/place.h"
#include "scene.h"

namespace streams::scene {

// Supplemental detail metadata fetched for the currently open/hero title (`Feed.Story`).
struct BrowseStory {
    std::string logo;
    std::string overview;
    std::string genre;
    std::int64_t year = 0;
    std::int64_t runtime_min = 0;
    std::int64_t seasons = 0;
    std::string age_label;
    std::string age_tone;
};

struct BrowseView {
    const streams::place::Place *place = nullptr;
    // Story for the hero (when on Hero/Top) or focused open card (when on Row).
    const BrowseStory *story = nullptr;
    // Milliseconds elapsed since a vertical row rise started (0..320 ms, `paint::Glide`).
    int rise_elapsed_ms = paint::Glide::RISE_MS;
    // +1 when rising from below (Down), -1 when descending from above (Up), 0 when settled.
    int rise_direction = 0;
    // Optional Profile Menu overlay drawn above the browse screen when non-null.
    const streams::gate::ProfileMenu *profile_menu = nullptr;
    const streams::gate::Person *menu_person = nullptr;
};

void buildBrowseScene(Frame &frame, const BrowseView &view, const Context &ctx);

} // namespace streams::scene

#endif // STREAMS_XBOX_SCENE_BROWSE_H
