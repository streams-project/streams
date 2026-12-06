# State

## Completed (2026-12-06, branch tasks/harmony-windows)
- Windows toolchain: Python, CMake, Ninja, VS Build Tools, DevEco Studio 6.1.1, QEMU, Oniro image.
- `apps/harmony/build-core.sh` builds `libbridge_c.a` for aarch64 and x86_64 OpenHarmony.

## Changed files
- `notes/00-index.md`, `notes/01-harmony-windows-setup.md`, `STATE.md`. No source files.

## Next slice (needs approval)
- Wire `apps/harmony` into a DevEco project and build a HAP. Spec first in `.tmp/`.
- Then run it on the Oniro emulator. Open: the scaffold targets `runtimeOS: HarmonyOS`; Oniro runs OpenHarmony.
