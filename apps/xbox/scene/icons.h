// Vector icon definitions shared by all Xbox scenes and painters (C++20, no platform headers).
//
// Every SVG path string and viewport size matches the Android TV drawables under
// `apps/android/surfaces/shared/src/main/res/drawable/icon_*.xml`.
#ifndef STREAMS_XBOX_SCENE_ICONS_H
#define STREAMS_XBOX_SCENE_ICONS_H

#include <cstdint>
#include <string_view>

namespace streams::scene {

enum class IconId : std::uint8_t {
    None = 0,
    Back,
    Bell,
    CaretDown,
    Check,
    CheckTick,
    Episodes,
    Erase,
    Gear,
    Globe,
    Grid,
    Home,
    HomeFilled,
    Info,
    Language,
    Leave,
    LockOpen,
    Locked,
    Love,
    LoveFilled,
    Next,
    Pause,
    Pencil,
    Person,
    Play,
    Plus,
    Question,
    Report,
    Restart,
    Search,
    Shift,
    Space,
    Speed,
    Subtitles,
    ThumbDown,
    ThumbDownFilled,
    ThumbUp,
    ThumbUpFilled,
    User,
    Count,
};

struct IconPath {
    const char *d = "";
    bool fill = true;
    float stroke_width = 0.0f;
};

struct IconSpec {
    float viewport = 24.0f;
    int path_count = 0;
    IconPath paths[3] = {};
};

// Returns the vector specification for `id` (empty spec when `id == IconId::None`).
const IconSpec &iconSpec(IconId id);

} // namespace streams::scene

#endif // STREAMS_XBOX_SCENE_ICONS_H
