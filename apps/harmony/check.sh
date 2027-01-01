#!/bin/sh
# Host checks for the C bridge, contract codec and touch surface. Device builds and
# Previewer rendering are separate checks using the DevEco SDK.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$root"

out=${TMPDIR:-/tmp}/streams-harmony-check
mkdir -p "$out"

case $(uname -s) in
Darwin) host="$(uname -m)-apple-darwin" ;;
Linux) host="$(uname -m)-unknown-linux-gnu" ;;
*) echo "no host target known for $(uname -s)" >&2; exit 1 ;;
esac

cc=${CC:-cc}
flags="-std=c11 -Wall -Wextra"
glue="apps/harmony/core/cpp"
include="-I platform/bridges/c -I $glue/test"

echo "== the bridge against a core that records what it was asked"
$cc $flags $include "$glue/napi_bridge.c" "$glue/test/napi_stub.c" "$glue/test/fake_core.c" \
    "$glue/test/bridge_test.c" -o "$out/bridge"
"$out/bridge"

echo
echo "== the bridge against a real static library built for $host"
CARGO_INCREMENTAL=0 cargo build --locked --profile native -p bridge-c --target "$host"
$cc $flags $include "$glue/napi_bridge.c" "$glue/test/napi_stub.c" "$glue/test/bridge_smoke.c" \
    "target/$host/native/libbridge_c.a" -o "$out/smoke"
"$out/smoke" platform/contract-proto/fixtures/2026-12-05

echo
echo "== the touch surface read against what it was written from"
python3 platform/tools/touch_check.py

echo
echo "== the packaged touch icon resources"
python3 apps/harmony/surfaces/touch/test/icon_resources_test.py

echo
echo "== the touch player and its skip marks"
python3 apps/harmony/surfaces/touch/test/watch_test.py

echo
echo "== the touch door, sign-in, and route switch"
python3 apps/harmony/surfaces/touch/test/door_test.py

if command -v node >/dev/null 2>&1; then
    echo
    echo "== the Harmony protobuf wire codec against contract fixtures"
    node apps/harmony/contract/test/wire_test.mjs

    echo
    echo "== the Harmony HTTP gzip negotiation and stream inflation"
    node apps/harmony/contract/test/http_gzip_test.mjs

    echo
    echo "== the Harmony downloads list and storage rules"
    node apps/harmony/contract/test/downloads_test.mjs
    node apps/harmony/contract/test/download_start_test.mjs

    echo
    echo "== the phone search request lifetime"
    node apps/harmony/surfaces/touch/test/search_requests_test.mjs

    echo
    echo "== the lines and pills of New & Popular"
    node apps/harmony/surfaces/touch/test/new_lines_test.mjs

    echo
    echo "== the Edit Profile save-on-change and serialization rules"
    node apps/harmony/surfaces/touch/test/profile_edit_test.mjs

    echo
    echo "== what a profile may watch up to"
    node apps/harmony/surfaces/touch/test/age_ratings_test.mjs

    echo
    echo "== what the player says when a problem is reported"
    node apps/harmony/surfaces/touch/test/report_test.mjs

    echo
    echo "== right-sized picture selection in Pick.ets"
    node apps/harmony/surfaces/touch/test/pick_test.mjs

    echo
    echo "== Settings About metadata and Arabic storage legend order"
    node apps/harmony/surfaces/touch/test/settings_test.mjs

    echo
    echo "== review-words High and Medium Harmony rules"
    node apps/harmony/surfaces/touch/test/review_words_test.mjs

    echo
    echo "== decoded PixelMap refcounting, byte budget, and low-memory cache rules"
    node apps/harmony/adapters/test/picture_cache_test.mjs

    echo
    echo "== off-main answer decoding and stale-generation guards"
    node apps/harmony/core/test/decoder_test.mjs
fi

echo
echo "Harmony host checks passed. This command does not compile ArkTS or run the app."
