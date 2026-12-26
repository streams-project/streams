#!/bin/bash
set -eu

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"

python3 "$HERE/write-brand.py"
mkdir -p "$HERE/Sources/CoreBridge/include" "$HERE/Sources/Contract" "$HERE/target"
cp "$ROOT/platform/bridges/c/core.h" "$HERE/Sources/CoreBridge/include/core.h"
# The addresses and the versions; the wire types are generated from the protobuf schema by the
# package's plugin (decision 82). The JSON types in Contract.swift must not be here as well.
rm -f "$HERE/Sources/Contract/Contract.swift"
cp "$ROOT/platform/contract/generated/types/ContractMetadata.swift" "$HERE/Sources/Contract/ContractMetadata.swift"
cp "$ROOT/platform/contract/generated/types/ContractWords.swift" "$HERE/Sources/Contract/ContractWords.swift"

if [ "${1:-}" = "--sync-only" ]; then
    echo "synced ABI 1 core.h and Contract.swift (skipped cargo build)"
    exit 0
fi

RAW_ARCHS="${ARCHS:-$(uname -m)}"
if [ "${CURRENT_ARCH:-}" != "undefined_arch" ] && [ -n "${CURRENT_ARCH:-}" ]; then
    RAW_ARCHS="$CURRENT_ARCH"
fi

PLAT="${PLATFORM_NAME:-appletvsimulator}"
case "$PLAT" in
    appletvos) KIND="tvos" ;;
    appletvsimulator) KIND="tvos" ;;
    iphoneos) KIND="ios" ;;
    iphonesimulator) KIND="ios" ;;
    xros) KIND="visionos" ;;
    xrsimulator) KIND="visionos" ;;
    macosx) KIND="macos" ;;
    *) echo "unknown platform ${PLAT:-}" >&2; exit 1 ;;
esac

# Each Apple platform keeps its own copy of the core, so a TV build and a phone build never
# overwrite each other. tvOS needs the standard library built from source; iOS ships it. visionOS
# is in the same position as tvOS -- both of its Rust targets are tier 3, so both want build-std.
#
# visionOS has not been built by this script on any machine yet, and the arch table below is where
# that shows. Rust 1.98.1 lists exactly two visionOS targets, `aarch64-apple-visionos` and
# `aarch64-apple-visionos-sim`, and no x86_64 one at all. So an x86_64 visionOS simulator build --
# which is what an Intel mac asks for, this one included -- has no target to build and is refused
# by name below rather than silently producing an archive with no slice in it. The device build and
# the arm64 simulator build are ordinary cross-compiles and need no special machine.
mkdir -p "$HERE/target/$KIND"
DEST="$HERE/target/$KIND/libbridge_c.a"
OUT_DIR="${CARGO_TARGET_DIR:-$HERE/target/cargo}"

ARCHIVES=()
TARGETS=()

for a in $RAW_ARCHS; do
    T=""
    S=""
    case "$a" in
        arm64|aarch64)
            case "$PLAT" in
                iphoneos) T="aarch64-apple-ios"; S="" ;;
                iphonesimulator) T="aarch64-apple-ios-sim"; S="" ;;
                appletvos) T="aarch64-apple-tvos"; S="-Z build-std=std,panic_unwind" ;;
                appletvsimulator) T="aarch64-apple-tvos-sim"; S="-Z build-std=std,panic_unwind" ;;
                xros) T="aarch64-apple-visionos"; S="-Z build-std=std,panic_unwind" ;;
                xrsimulator) T="aarch64-apple-visionos-sim"; S="-Z build-std=std,panic_unwind" ;;
                macosx) T="aarch64-apple-darwin"; S="" ;;
            esac
            ;;
        x86_64)
            case "$PLAT" in
                iphoneos|iphonesimulator) T="x86_64-apple-ios"; S="" ;;
                appletvos|appletvsimulator) T="x86_64-apple-tvos"; S="-Z build-std=std,panic_unwind" ;;
                macosx) T="x86_64-apple-darwin"; S="" ;;
                xros|xrsimulator)
                    # Said out loud and not skipped. A `continue` here would leave ARCHIVES empty
                    # and this script would exit 0 having written no library, which is the shape of
                    # a quiet pass this repository exists to prevent.
                    echo "no rust target for x86_64 visionOS: rustc offers aarch64-apple-visionos" >&2
                    echo "and aarch64-apple-visionos-sim only, so an x86_64 visionOS build needs" >&2
                    echo "either an arm64 mac or an x86_64-apple-visionos-sim target in rustc" >&2
                    exit 1
                    ;;
            esac
            ;;
        *)
            continue
            ;;
    esac

    already=0
    for prev in "${TARGETS[@]-}"; do
        if [ "$prev" = "$T" ]; then already=1; break; fi
    done
    if [ "$already" -eq 1 ]; then continue; fi

    TARGETS+=("$T")
    ARCHIVE="$OUT_DIR/$T/native/libbridge_c.a"
    ARCHIVES+=("$ARCHIVE")

    cd "$ROOT"
    CARGO_CMD=(cargo)
    if ! cargo --version >/dev/null 2>&1; then
        CARGO_CMD=(cargo +stable)
    fi
    # shellcheck disable=SC2086
    RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR="$OUT_DIR" CARGO_BUILD_JOBS=3 \
        nice -n 10 "${CARGO_CMD[@]}" build --locked --profile native -p bridge-c \
        --target "$T" $S
done

if [ ${#ARCHIVES[@]} -eq 1 ]; then
    cp "${ARCHIVES[0]}" "$DEST"
elif [ ${#ARCHIVES[@]} -gt 1 ]; then
    lipo -create -output "$DEST" "${ARCHIVES[@]}"
fi
