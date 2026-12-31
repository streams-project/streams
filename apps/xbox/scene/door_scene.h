// Door scenes: Landing (showreel + trending title cards) and Sign In (phone code + remote keyboard).
//
// Twin of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/door/Door.kt` and `SignIn.kt`.
// Plain C++20, zero platform headers.
#ifndef STREAMS_XBOX_SCENE_DOOR_H
#define STREAMS_XBOX_SCENE_DOOR_H

#include <cstdint>
#include <string>
#include <string_view>
#include <vector>

#include "../surfaces/remote/door.h"
#include "scene.h"

namespace streams::scene {

// Visual metadata for one trending title card on the landing (`Door.kt:TitleCard`).
struct DoorCardVisual {
    std::string key;
    std::string name;
    std::string backdrop;
    std::string logo;
    std::string overview;
    std::string genre;
    std::int64_t year = 0;
    std::int64_t runtime_min = 0;
    std::int64_t seasons = 0;
    std::string age_label;
    std::string age_tone;
};

struct DoorLandingView {
    const streams::door::Landing *landing = nullptr;
    const std::vector<DoorCardVisual> *visuals = nullptr;
    // Animation state: previous page index and milliseconds elapsed since `page` changed (320 ms Glide).
    int from_page = 0;
    int move_elapsed_ms = 320;
    // Optional local showreel poster frame when video surface is not running.
    std::string_view showreel_poster;
};

struct SignInView {
    const streams::door::SignIn *sign_in = nullptr;
    std::string_view notice;
    // Full QR activation URL (e.g. `https://.../activate?code=XXXX`) for rendering the QR matrix.
    std::string_view qr_url;
};

void buildDoorLanding(Frame &frame, const DoorLandingView &view, const Context &ctx);
void buildSignInScene(Frame &frame, const SignInView &view, const Context &ctx);

} // namespace streams::scene

#endif // STREAMS_XBOX_SCENE_DOOR_H
