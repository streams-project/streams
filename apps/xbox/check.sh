#!/bin/sh
# Builds and runs everything in this folder that can run without an Xbox or Windows SDK.
#
# Twenty-nine suites on macOS (twenty-eight on Linux). The core boundary (`host/`) needs the C
# bridge built as a static library for whatever machine this is; `surfaces/remote/`, `wire/`, and
# `scene/` need nothing but a C++20 compiler; `preview/` runs on macOS using CoreGraphics/CoreText
# to verify the scene painter. `windows/` is not compiled here because no MSVC / Windows SDK
# toolchain exists on macOS.
#
# The root `./check` is the whole of CI and it does not call this: it carries no C++ compiler and
# `platform/tools/check_rings.py` has no `xbox` family. So this runs when a person types it, and the
# first time the C ABI, the core's config shape, the brand or the contract moves, nothing will
# notice but this script.
#
# It proves nothing about an Xbox. What it proves is that the pieces that do not need one are
# correct: bytes cross the boundary, a controller speaks the six words of a remote, the drawn
# numbers are the brand's and the reference's, the remote reaches the stop it should on a page of
# rows, on a title's own three pages, on the profile gate and on the door, no move on the keyboard
# leaves the grid from any of its three hundred and sixty stops, and a C++ surface reads the
# contract with nothing between it and the generated header.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$root"

out=${TMPDIR:-/tmp}/streams-xbox-check
mkdir -p "$out"

case $(uname -s) in
Darwin) host="$(uname -m)-apple-darwin" ;;
Linux) host="$(uname -m)-unknown-linux-gnu" ;;
*) echo "no host target known for $(uname -s)" >&2; exit 1 ;;
esac

contract=platform/contract/generated/types
# The wire the generated header itself names, so the fixtures are never chosen by a date written
# twice.
wire=$(sed -n 's/^inline constexpr std::string_view wire_version = "\(.*\)";$/\1/p' \
    "$contract/Contract.hpp")
fixtures=platform/contract/fixtures/$wire/valid

cxx=${CXX:-c++}
flags="-std=c++17 -Wall -Wextra"

echo "== the input grammar, which needs no core"
$cxx $flags apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/remote_test.cpp \
    -o "$out/remote"
"$out/remote"

echo
# Keep generated shape constants in the build folder, including for title.cpp's paint dependency.
python3 apps/xbox/shape.py brand.json > "$out/brand_shape.h"
echo "== the drawing numbers, held against brand.json and the television reference"
$cxx $flags -I"$out" apps/xbox/surfaces/remote/paint.cpp apps/xbox/surfaces/remote/paint_test.cpp \
    -o "$out/paint"
"$out/paint" brand.json reference/netflix-on-the-tv.md

echo
echo "== where the remote is on a page, and where a row opens when it comes back"
$cxx $flags apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/place.cpp \
    apps/xbox/surfaces/remote/place_test.cpp -o "$out/place"
"$out/place"

echo
echo "== where the remote is on a title's own pages, and what Play asks for"
$cxx $flags -I"$out" apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/place.cpp \
    apps/xbox/surfaces/remote/paint.cpp apps/xbox/surfaces/remote/title.cpp \
    apps/xbox/surfaces/remote/title_test.cpp -o "$out/title"
"$out/title"

echo
echo "== calendar days: full dates, coming-soon 11-month rule, locales and invalid inputs"
$cxx $flags apps/xbox/surfaces/remote/days.cpp apps/xbox/surfaces/remote/days_test.cpp \
    -o "$out/days"
"$out/days"

echo
echo "== the profile gate, the pencil, the lock panel, and the profile editor and adder"
$cxx $flags apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/days.cpp apps/xbox/surfaces/remote/settings.cpp \
    apps/xbox/surfaces/remote/gate.cpp apps/xbox/surfaces/remote/gate_test.cpp -o "$out/gate"
"$out/gate"

echo
echo "== get help, the help centre, article reading, and problem screens"
$cxx $flags -I "$contract" apps/xbox/surfaces/remote/remote.cpp \
    apps/xbox/surfaces/remote/help.cpp apps/xbox/surfaces/remote/help_test.cpp \
    -o "$out/help"
"$out/help" strings/en.json

echo
echo "== settings: the seven sections, subtitle preview, language grid, and confirm prompts"
$cxx $flags -I "$contract" apps/xbox/surfaces/remote/remote.cpp \
    apps/xbox/surfaces/remote/keys.cpp apps/xbox/surfaces/remote/days.cpp \
    apps/xbox/surfaces/remote/settings.cpp apps/xbox/surfaces/remote/settings_test.cpp \
    -o "$out/settings"
"$out/settings" strings/en.json

echo
echo "== notifications: one column, focus kept by notice id, scroll, read-ahead, and speech"
$cxx $flags -I "$contract" apps/xbox/surfaces/remote/remote.cpp \
    apps/xbox/surfaces/remote/keys.cpp apps/xbox/surfaces/remote/days.cpp \
    apps/xbox/surfaces/remote/settings.cpp apps/xbox/surfaces/remote/notifications.cpp \
    apps/xbox/surfaces/remote/notifications_test.cpp -o "$out/notifications"
"$out/notifications" strings/en.json

echo
echo "== search: seven-across letter grid, Hangul composition, suggestions, genres, and results"
$cxx $flags -I "$contract" apps/xbox/surfaces/remote/remote.cpp \
    apps/xbox/surfaces/remote/keys.cpp apps/xbox/surfaces/remote/place.cpp \
    apps/xbox/surfaces/remote/days.cpp apps/xbox/surfaces/remote/settings.cpp \
    apps/xbox/surfaces/remote/search.cpp apps/xbox/surfaces/remote/search_test.cpp \
    -o "$out/search"
"$out/search" strings/en.json

echo
echo "== the keyboard: every key from every key, in all four directions"
$cxx $flags apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/keys_test.cpp -o "$out/keys"
"$out/keys"

echo
echo "== the door: the landing, the two ways in, and the keyboard under one of them"
$cxx $flags apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/door.cpp apps/xbox/surfaces/remote/door_test.cpp -o "$out/door"
"$out/door"

echo
echo "== the player: TimeWindow skip marks, the transport bar, the ratings, and the track lists"
$cxx $flags -I "$contract" apps/xbox/surfaces/remote/remote.cpp \
    apps/xbox/surfaces/remote/watch.cpp apps/xbox/surfaces/remote/watch_test.cpp \
    -o "$out/watch"
"$out/watch" strings/en.json

echo
echo "== reading the contract into a page, held against the contract's own $wire fixtures"
$cxx $flags -I "$contract" apps/xbox/surfaces/remote/remote.cpp \
    apps/xbox/surfaces/remote/keys.cpp apps/xbox/surfaces/remote/place.cpp \
    apps/xbox/surfaces/remote/days.cpp \
    apps/xbox/surfaces/remote/settings.cpp apps/xbox/surfaces/remote/help.cpp \
    apps/xbox/surfaces/remote/gate.cpp apps/xbox/surfaces/remote/notifications.cpp \
    apps/xbox/surfaces/remote/search.cpp apps/xbox/surfaces/remote/title.cpp \
    apps/xbox/surfaces/remote/watch.cpp \
    apps/xbox/surfaces/remote/reading.cpp apps/xbox/surfaces/remote/reading_test.cpp \
    -o "$out/reading"
"$out/reading" "$fixtures"

echo
echo "== the protobuf reader, held against the .pb fixtures Rust writes"
$cxx $flags -I "$contract" -I apps/xbox/wire apps/xbox/wire/proto_reader.cpp \
    apps/xbox/wire/proto_reader_test.cpp -o "$out/proto"
"$out/proto" platform/contract-proto/fixtures/2026-12-05 "$fixtures"

echo
echo "== the C++20 scene layer and shared parts: primitives, RTL, icons, zero-alloc reuse"
$cxx -std=c++20 -Wall -Wextra -I"$out" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/scene/icons.cpp apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp \
    apps/xbox/scene/scene_test.cpp -o "$out/scene"
"$out/scene"

echo
echo "== door scenes: landing showreel, trending cards, sign-in phone & remote"
$cxx -std=c++20 -Wall -Wextra -I"$out" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/door.cpp apps/xbox/scene/icons.cpp \
    apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp apps/xbox/scene/door_scene.cpp \
    apps/xbox/scene/door_scene_test.cpp -o "$out/door_scene"
"$out/door_scene"

echo
echo "== profile gate scenes: chooser, PIN panel, editor (menu/name/icon/language/lock), adder"
$cxx -std=c++20 -Wall -Wextra -I"$out" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/days.cpp apps/xbox/surfaces/remote/settings.cpp \
    apps/xbox/surfaces/remote/gate.cpp apps/xbox/scene/icons.cpp \
    apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp apps/xbox/scene/gate_scene.cpp \
    apps/xbox/scene/gate_scene_test.cpp -o "$out/gate_scene"
"$out/gate_scene"

echo
echo "== browse scenes: top bar, hero billboard, open row, top 10, progress, profile menu"
$cxx -std=c++20 -Wall -Wextra -I"$out" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/days.cpp apps/xbox/surfaces/remote/settings.cpp \
    apps/xbox/surfaces/remote/gate.cpp apps/xbox/scene/icons.cpp \
    apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp apps/xbox/scene/browse_scene.cpp \
    apps/xbox/scene/browse_scene_test.cpp -o "$out/browse_scene"
"$out/browse_scene"

echo
echo "== title page scenes: summary, reactions, credits, more like this, reminder"
$cxx -std=c++20 -Wall -Wextra -I"$out" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/title.cpp apps/xbox/scene/icons.cpp \
    apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp apps/xbox/scene/title_scene.cpp \
    apps/xbox/scene/title_scene_test.cpp -o "$out/title_scene"
"$out/title_scene"

echo
echo "== episodes scene: season rail, 459x261 episode cards, progress bar, culling"
$cxx -std=c++20 -Wall -Wextra -I"$out" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/title.cpp apps/xbox/scene/icons.cpp \
    apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp apps/xbox/scene/title_scene.cpp \
    apps/xbox/scene/episodes_scene.cpp apps/xbox/scene/episodes_scene_test.cpp \
    -o "$out/episodes_scene"
"$out/episodes_scene"

echo
echo "== search scene: 7-across letter grid, suggestions, genres, 4-across results, RTL"
$cxx -std=c++20 -Wall -Wextra -I"$out" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/days.cpp apps/xbox/surfaces/remote/settings.cpp \
    apps/xbox/surfaces/remote/search.cpp apps/xbox/scene/icons.cpp \
    apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp apps/xbox/scene/search_scene.cpp \
    apps/xbox/scene/search_scene_test.cpp -o "$out/search_scene"
"$out/search_scene"

echo
echo "== notifications scene: heading, empty state, 1660x261 cards, unread weight, culling"
$cxx -std=c++20 -Wall -Wextra -I"$out" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/days.cpp apps/xbox/surfaces/remote/settings.cpp \
    apps/xbox/surfaces/remote/notifications.cpp apps/xbox/scene/icons.cpp \
    apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp \
    apps/xbox/scene/notifications_scene.cpp apps/xbox/scene/notifications_scene_test.cpp \
    -o "$out/notifications_scene"
"$out/notifications_scene"

echo
echo "== settings scene: 7 sections, boxless right pane, subtitle preview, language grid, confirm"
$cxx -std=c++20 -Wall -Wextra -I"$out" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/days.cpp apps/xbox/surfaces/remote/settings.cpp \
    apps/xbox/scene/icons.cpp apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp \
    apps/xbox/scene/settings_scene.cpp apps/xbox/scene/settings_scene_test.cpp \
    -o "$out/settings_scene"
"$out/settings_scene"

echo
echo "== help scene: get help, help centre, article/policy reader, network check"
$cxx -std=c++20 -Wall -Wextra -I"$out" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/help.cpp apps/xbox/scene/icons.cpp \
    apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp \
    apps/xbox/scene/help_scene.cpp apps/xbox/scene/help_scene_test.cpp \
    -o "$out/help_scene"
"$out/help_scene"

echo
echo "== watch scene: player controls, skip marks, ratings, track panel, RTL"
$cxx -std=c++20 -Wall -Wextra -I"$out" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/title.cpp apps/xbox/surfaces/remote/watch.cpp \
    apps/xbox/scene/icons.cpp \
    apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp \
    apps/xbox/scene/watch_scene.cpp apps/xbox/scene/watch_scene_test.cpp \
    -o "$out/watch_scene"
"$out/watch_scene"

echo
echo "== status scenes: waiting, empty, problem (not found / upgrade / offline), lost"
$cxx -std=c++20 -Wall -Wextra -I"$out" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/help.cpp apps/xbox/scene/icons.cpp \
    apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp \
    apps/xbox/scene/status_scene.cpp apps/xbox/scene/status_scene_test.cpp \
    -o "$out/status_scene"
"$out/status_scene"

echo
echo "== screen rules audit: safe area (96/54 px) and minimum sizes (64/30/24 px) across all screens"
$cxx -std=c++20 -Wall -Wextra -I"$out" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/days.cpp apps/xbox/surfaces/remote/door.cpp \
    apps/xbox/surfaces/remote/gate.cpp apps/xbox/surfaces/remote/title.cpp \
    apps/xbox/surfaces/remote/search.cpp apps/xbox/surfaces/remote/notifications.cpp \
    apps/xbox/surfaces/remote/settings.cpp apps/xbox/surfaces/remote/help.cpp \
    apps/xbox/surfaces/remote/watch.cpp \
    apps/xbox/scene/icons.cpp apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp \
    apps/xbox/scene/door_scene.cpp apps/xbox/scene/gate_scene.cpp \
    apps/xbox/scene/browse_scene.cpp apps/xbox/scene/title_scene.cpp \
    apps/xbox/scene/episodes_scene.cpp apps/xbox/scene/search_scene.cpp \
    apps/xbox/scene/notifications_scene.cpp apps/xbox/scene/settings_scene.cpp \
    apps/xbox/scene/help_scene.cpp apps/xbox/scene/watch_scene.cpp \
    apps/xbox/scene/status_scene.cpp \
    apps/xbox/scene/screen_rules_test.cpp -o "$out/screen_rules_test"
"$out/screen_rules_test"

echo
echo "== console package logos and splash screens generated from brand.json"
python3 apps/xbox/make_assets.py brand.json "$out/assets" --check --check-windows

echo
echo "== procedural navigation sounds: duration, quiet level, zero endpoints, distinct waveforms"
$cxx -std=c++20 -Wall -Wextra apps/xbox/app/sound.cpp apps/xbox/app/sound_test.cpp -o "$out/sound_test"
"$out/sound_test"

echo
echo "== artwork residency, in-flight deduplication and retry"
$cxx -std=c++20 -Wall -Wextra apps/xbox/app/artwork_test.cpp -o "$out/artwork_test"
"$out/artwork_test"

echo
echo "== playback attempt headers and range requests"
$cxx -std=c++20 -Wall -Wextra apps/xbox/app/media_request_test.cpp -o "$out/media_request_test"
"$out/media_request_test"

echo
echo "== redraw scheduling while the screen is still"
$cxx -std=c++20 -Wall -Wextra apps/xbox/app/frame_schedule_test.cpp -o "$out/frame_schedule_test"
"$out/frame_schedule_test"

echo
echo "== plain C++20 app controller: screens, back stack, focus memory, RTL, 0-alloc focus moves"
$cxx -std=c++20 -Wall -Wextra -I"$out" -I"$contract" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/days.cpp apps/xbox/surfaces/remote/door.cpp \
    apps/xbox/surfaces/remote/gate.cpp apps/xbox/surfaces/remote/title.cpp \
    apps/xbox/surfaces/remote/search.cpp apps/xbox/surfaces/remote/notifications.cpp \
    apps/xbox/surfaces/remote/settings.cpp apps/xbox/surfaces/remote/help.cpp \
    apps/xbox/surfaces/remote/watch.cpp apps/xbox/surfaces/remote/reading.cpp \
    apps/xbox/scene/icons.cpp apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp \
    apps/xbox/scene/door_scene.cpp apps/xbox/scene/gate_scene.cpp \
    apps/xbox/scene/browse_scene.cpp apps/xbox/scene/title_scene.cpp \
    apps/xbox/scene/episodes_scene.cpp apps/xbox/scene/search_scene.cpp \
    apps/xbox/scene/notifications_scene.cpp apps/xbox/scene/settings_scene.cpp \
    apps/xbox/scene/help_scene.cpp apps/xbox/scene/watch_scene.cpp \
    apps/xbox/scene/status_scene.cpp \
    apps/xbox/app/app.cpp apps/xbox/app/app_test.cpp \
    -o "$out/app_test"
"$out/app_test"

if [ "$(uname -s)" = "Darwin" ]; then
echo
echo "== the macOS CoreGraphics/CoreText preview painter and comparison sheet composer"
$cxx -std=c++20 -Wall -Wextra -I"$out" \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/scene/icons.cpp apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp \
    apps/xbox/preview/mac_painter.cpp apps/xbox/preview/preview_smoke.cpp \
    -framework CoreGraphics -framework CoreText -framework ImageIO -framework CoreFoundation \
    -o "$out/preview_smoke"
"$out/preview_smoke" "$out"
fi

echo
echo "== the core boundary, against a real static library built for $host"
CARGO_INCREMENTAL=0 cargo build --locked --profile native -p bridge-c --target "$host"
$cxx $flags -I platform/bridges/c apps/xbox/host/core_host.cpp apps/xbox/host/smoke_test.cpp \
    "target/$host/native/libbridge_c.a" -o "$out/smoke"
"$out/smoke" platform/contract-proto/fixtures/2026-12-05

echo
echo "== protobuf wire codec and App driven by the real native Rust core"
$cxx -std=c++20 -Wall -Wextra -I"$out" -I"$contract" -I platform/bridges/c -I apps/xbox/wire \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/days.cpp apps/xbox/surfaces/remote/door.cpp \
    apps/xbox/surfaces/remote/gate.cpp apps/xbox/surfaces/remote/title.cpp \
    apps/xbox/surfaces/remote/search.cpp apps/xbox/surfaces/remote/notifications.cpp \
    apps/xbox/surfaces/remote/settings.cpp apps/xbox/surfaces/remote/help.cpp \
    apps/xbox/surfaces/remote/watch.cpp apps/xbox/surfaces/remote/reading.cpp \
    apps/xbox/scene/icons.cpp apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp \
    apps/xbox/scene/door_scene.cpp apps/xbox/scene/gate_scene.cpp \
    apps/xbox/scene/browse_scene.cpp apps/xbox/scene/title_scene.cpp \
    apps/xbox/scene/episodes_scene.cpp apps/xbox/scene/search_scene.cpp \
    apps/xbox/scene/notifications_scene.cpp apps/xbox/scene/settings_scene.cpp \
    apps/xbox/scene/help_scene.cpp apps/xbox/scene/watch_scene.cpp \
    apps/xbox/scene/status_scene.cpp \
    apps/xbox/host/core_host.cpp \
    apps/xbox/wire/proto_reader.cpp apps/xbox/wire/proto_codec.cpp \
    apps/xbox/app/app.cpp apps/xbox/app/core_wire_bridge.cpp \
    apps/xbox/wire/proto_codec_test.cpp \
    "target/$host/native/libbridge_c.a" -o "$out/proto_codec_test"
"$out/proto_codec_test" platform/contract-proto/fixtures/2026-12-05

if [ "$(uname -s)" = "Darwin" ]; then
echo
echo "== macOS live proof host (App + CoreWireBridge + libbridge_c.a + libcurl + mac_painter)"
$cxx -std=c++20 -O2 -Wall -Wextra -I"$out" -I"$contract" -I platform/bridges/c -I apps/xbox/wire \
    apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/paint.cpp \
    apps/xbox/surfaces/remote/place.cpp apps/xbox/surfaces/remote/keys.cpp \
    apps/xbox/surfaces/remote/days.cpp apps/xbox/surfaces/remote/door.cpp \
    apps/xbox/surfaces/remote/gate.cpp apps/xbox/surfaces/remote/title.cpp \
    apps/xbox/surfaces/remote/search.cpp apps/xbox/surfaces/remote/notifications.cpp \
    apps/xbox/surfaces/remote/settings.cpp apps/xbox/surfaces/remote/help.cpp \
    apps/xbox/surfaces/remote/watch.cpp apps/xbox/surfaces/remote/reading.cpp \
    apps/xbox/scene/icons.cpp apps/xbox/scene/scene.cpp apps/xbox/scene/parts.cpp \
    apps/xbox/scene/door_scene.cpp apps/xbox/scene/gate_scene.cpp \
    apps/xbox/scene/browse_scene.cpp apps/xbox/scene/title_scene.cpp \
    apps/xbox/scene/episodes_scene.cpp apps/xbox/scene/search_scene.cpp \
    apps/xbox/scene/notifications_scene.cpp apps/xbox/scene/settings_scene.cpp \
    apps/xbox/scene/help_scene.cpp apps/xbox/scene/watch_scene.cpp \
    apps/xbox/scene/status_scene.cpp \
    apps/xbox/host/core_host.cpp \
    apps/xbox/wire/proto_reader.cpp apps/xbox/wire/proto_codec.cpp \
    apps/xbox/app/app.cpp apps/xbox/app/core_wire_bridge.cpp \
    apps/xbox/preview/mac_painter.cpp apps/xbox/preview/mac_host.cpp \
    "target/$host/native/libbridge_c.a" \
    -lcurl -framework CoreGraphics -framework CoreText -framework ImageIO -framework CoreFoundation \
    -o "$out/mac_host"
fi

echo
echo "all suites held. No test here touches an Xbox, WinRT, Direct2D, a real TV, or a controller."
