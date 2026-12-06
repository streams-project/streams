# State

## Completed (2026-12-06, branch tasks/harmony-windows)
- Windows toolchain: Python 3.12, CMake, Ninja, VS Build Tools, DevEco Studio 6.1.1, QEMU 11.1.0, Oniro v7.0.4 image.
- `apps/harmony/build-core.sh` builds `libbridge_c.a` for aarch64 and x86_64 OpenHarmony.
- Fixed all 22 ArkTS compile errors in `apps/harmony` (`Host.ets`, `Pictures.ets`, `Gate.ets`, `Header.ets`, `Home.ets`, `Search.ets`, `Watch.ets`) and stripped UTF-8 BOM from all 28 generated SVG icons.
- Brought DevEco project wrapper into `apps/harmony/app/` with `apps/harmony/build-hap.ps1` (`-Product oniro|default`, `-Sign`, `-Server <url>`); both HarmonyOS (`default`) and OpenHarmony (`oniro`) build with 0 errors and 0 ArkTS warnings.
- Replaced all stub adapters with real HarmonyOS/OpenHarmony adapters in `apps/harmony/adapters/`:
  - `FileStore.ets` (`@kit.CoreFileKit`)
  - `AssetSecrets.ets` (`@kit.AssetStoreKit`) — verified login persists across `aa force-stop` + relaunch via `POST /v1/auth/refresh`
  - `ImagePictures.ets` (`@kit.NetworkKit` + `@kit.ImageKit`) — verified posters, `/mark.svg`, and `effectKit` billboard tint extraction live on Oniro
  - `AvPlayer.ets` (`@kit.MediaKit`) — verified live H.264/AAC MP4 streaming (`206` Range), `first_frame`, video frame rendering on `XComponent`, and `POST /v1/commands` progress reporting on Oniro
  - `AvReel.ets` (`@kit.MediaKit`), `HttpNetwork.ets` (`@kit.NetworkKit` + `connection`), `HarmonyMachine.ets` (`@kit.BasicServicesKit` + `@kit.CryptoArchitectureKit` + `@kit.LocalizationKit`).

## Changed files
- `apps/harmony/app/`, `apps/harmony/build-hap.ps1`, `apps/harmony/.gitignore`, `apps/harmony/core/cpp/CMakeLists.txt`, `apps/harmony/contract/effects.ts`
- `apps/harmony/core/Host.ets`, `apps/harmony/surfaces/touch/{Gate,Header,Home,Pictures,Search,Watch}.ets`
- `apps/harmony/adapters/{AssetSecrets,AvPlayer,AvReel,FileStore,HarmonyMachine,HttpNetwork,ImagePictures}.ets`
- `platform/tools/check_rings.py`, `notes/01-harmony-windows-setup.md`, `STATE.md`

## Open / Next slice
- Push `tasks/harmony-windows` to GitHub (both `.config/github*.env` tokens returned 401; needs interactive GCM sign-in or fresh PAT).
- Exercise remaining touch screens (Title page, Search, Notifications, profile edit/PIN) and `AvReel` against a full backend, plus real-device verification of per-source `AVPlayer` headers (Q5).
- Later: protobuf handle (`D6d`/`D6e`), pointer surface (desktop/2in1), and remote surface (TV).
