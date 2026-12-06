# State

## Completed (2026-12-06, branch tasks/harmony-windows)
- Windows toolchain: Python 3.12, CMake, Ninja, VS Build Tools, DevEco Studio 6.1.1, QEMU 11.1.0, Oniro v7.0.4 image.
- `apps/harmony/build-core.sh` builds `libbridge_c.a` for aarch64 and x86_64 OpenHarmony.
- Fixed all 22 ArkTS compile errors in `apps/harmony` (`Host.ets`, `Pictures.ets`, `Gate.ets`, `Header.ets`, `Home.ets`, `Search.ets`, `Watch.ets`) and added minimal boot adapters in `apps/harmony/adapters/StubAdapters.ets`.
- Built both HarmonyOS (`default`, 14.6 MB) and OpenHarmony (`oniro`, 14.7 MB) HAPs linking `napi_bridge.c` + `libbridge_c.a` with 0 errors.
- Booted Oniro v7.0.4 (OpenHarmony 7.0 API 26, TCG mode), signed the OpenHarmony HAP offline, installed and launched `watch.streams.app` (`EntryAbility`): `libstreamscore.so` loaded via Node-API, Rust core opened and stepped, `HttpNetwork` hit `https://streams.watch/v1/hello`, and `DoorScreen` rendered with 0 crashes.

## Changed files
- `apps/harmony/core/Host.ets`, `apps/harmony/surfaces/touch/{Gate,Header,Home,Pictures,Search,Watch}.ets`, `apps/harmony/adapters/StubAdapters.ets`.
- `notes/01-harmony-windows-setup.md`, `STATE.md`.
- External scaffold project: `C:\Users\ibrahim\DevEcoStudioProjects\Streams` (not yet committed into repo).

## Next slice
- Point the app at a real Streams backend URL (or local server) to exercise full Sign-In -> Profiles -> Home -> Title -> Watch flows on Oniro.
- Replace stub adapters (`AssetStoreKit` Secrets, `CoreFileKit` Store, `ImageKit` Pictures, `AVPlayer` Player/Reel, `connection` Network watch).
- Decide whether to bring the DevEco project wrapper into `apps/harmony/` in git, and commit/push `tasks/harmony-windows`.
