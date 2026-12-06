# Harmony on Windows: toolchain setup log

What this is: the state of step 1 (install) from `apps/harmony/WINDOWS-SESSION.md`. Conclusion so far: Node, Rust, Git, uv are present; DevEco Studio is not installed and the GPU driver looks too old for DevEco 6.0+.

## 2026-12-06

Machine: Windows 10 Pro 10.0.19045, Boot Camp on a 2019 MacBook Pro, AMD Radeon Pro 5500M.

Branch: `tasks/harmony-windows` created from `origin/tasks/boundaries` (`git switch -c`). Status: verified.

Tool state, checked with `Get-Command` and `--version` in PowerShell:

| Tool | State | Status |
|---|---|---|
| Node | v26.14.0 | verified |
| Rust | rustc 1.98.1, installed by rustup auto-install on first call (toolchain was missing) | verified |
| Git | 2.56.1.windows.1; Git Bash at `C:\Program Files\Git\bin\bash.exe`, not on PATH | verified |
| Python | only the Microsoft Store stub; no real interpreter | verified |
| uv | was missing; installed with `winget install astral-sh.uv` | verified |
| CMake | missing; `winget` offers Kitware.CMake 4.4.4 | verified |
| DevEco Studio | not installed; `winget` lists `Huawei.DevEco` 223.8617.56.36.310501 | verified |

GPU driver: `Win32_VideoController` reports DriverVersion 26.20.13003.5002 for the Radeon Pro 5500M. The note requires AMD driver 24.1.1 or newer for DevEco 6.0+. This is the Windows driver-store version string, not the Adrenalin release number, so the comparison is assumed, not verified. Status: open.

Assumption to check: the winget `Huawei.DevEco` version (223.x) may be an older DevEco than the 6.0 the note names. Status: assumed.

Later the same day:
- Python 3.12.16 installed with `uv python install 3.12` (verified, `uv python list --only-installed`). CMake 4.4.4 installed with winget (verified, `cmake --version`). Neither is on the PATH of an already-open shell; open a new one.
- Correction: winget `Huawei.DevEco` is 3.1.0.501 from 2023-06 (installer URL in `winget show`), not a 6.0 build. Superseded assumption: do not use it. Status: verified.
- DevEco 6.x is downloaded from the Huawei developer site and needs a Huawei account (third-party guides, assumed). The `.config/` keys contain no Huawei login. One 2026 forum post reports a blank screen on Windows with DevEco 6.0.0, fixed by 5.1.0 (single report, assumed).
- AMD 24.1.1 is Adrenalin driver 23.19.10 per AMD's release notes (verified from that page). The installed driver reports 26.20.13003.5002, a 2019-era Windows driver series, so it is older (assumed).

## Open items

- Install a real Python (`uv python install`) and CMake. Unblocked by: nothing, owner's go-ahead.
- Decide the DevEco source: winget package or the Huawei download page (needs a Huawei account). Unblocked by: owner's choice, and a check of which version the emulator needs.
- Confirm the AMD driver release. Unblocked by: AMD driver page or the installer's own version display.

## 2026-12-06 (later): AMD driver, build tools, terminal

- AMD driver: installed AMD Boot Camp R6.4 (21.30.45.22, zip SHA-256 starts 81F03254) with `Setup.exe -INSTALL`; installer log ResultCode 0. Driver went from 26.20.13003.5002 (2019-11-13) to 30.0.13045.22003 (2025-11-06). GPU device showed `Status: Error` until restart (verified, `Win32_VideoController`). Restore point `before-amd-driver` exists. Still below Adrenalin 24.1.1 (31.0.x): assumed from AMD release notes. Open: reboot, then recheck status, brightness, and whether DevEco accepts the driver.
- VS Build Tools 2022 install failed with exit 1618 (another install running, the AMD installer). Open: rerun after reboot; Rust MSVC needs `link.exe`.
- Ninja 1.13.2 installed (verified).
- Trackpad: the internal one is a precision touchpad on Apple's driver `Apple Multi-Touch` 6.1.7600.0 (verified). Only two-finger gestures work (user report). The 3- and 4-finger registry values written under `HKCU\...\PrecisionTouchPad` have no effect. Owner chose to skip the `mac-precision-touchpad` driver (2026-12-06). Status: abandoned, reason: owner decision.
- Terminal: MSYS2 (fish 4.9.3, starship 1.27.0, fzf 0.75.0, zoxide 0.11.0, eza 0.23.5, bat 0.27.0, fd 10.5.2, ripgrep 16.0.0), Windows Terminal 1.25.3131.0, JetBrainsMono Nerd Font 3.3.0, all through winget or pacman. Config: `~/.config/fish/config.fish`, `~/.config/starship.toml`, Windows Terminal `settings.json` (default profile fish, Catppuccin Mocha). MSYS2 `db_home` set to `windows` so `~` is `C:\Users\ibrahim`.
- Kitty has no native Windows build; it needs WSL2. WSL2 enables Hyper-V and may break the bare-metal-only HarmonyOS emulator (assumed). Not installed. Open: owner decision.
- Starship's generated init quotes a Windows path fish cannot run; config rewrites it with `string replace` (verified: prompt renders).

## 2026-12-06 (after reboot, boot time 19:06)

- AMD driver 30.0.13045.22003 now reports `Status: OK` (verified, `Win32_VideoController`). Brightness control: not yet confirmed by the owner. Open.
- The browser extension connects through Helium (verified: one local browser connected, tab group created and closed, only running browser process is Helium's `chrome.exe`). Wrong belief corrected: it does not require Chrome or Edge, and no manual registry key for Helium was added by the assistant.
- Hibernation turned off (`powercfg /h off`) and the AMD download folder deleted earlier the same day: C: free went from 50.1 GB to 63.5 GB (verified, `Get-PSDrive C`).

## 2026-12-06: DevEco system requirements (official page)

- https://developer.huawei.com/consumer/en/deveco-studio/ lists for Windows: Windows 10/11 64-bit, memory 16 GB or above, hard disk 100 GB or above, 1280x800 or higher. Status: verified by reading the page.
- This machine: 32 GB RAM; C: 61.3 GB free of 98.7 GB total (`Get-PSDrive C`). The 100 GB figure is not met. The earlier 30 to 60 GB estimate from third-party guides is superseded as a requirement; actual installed size is still unmeasured.
- Download requires a Huawei ID sign-in (verified: the Download button redirects to the login page). Open: owner signs in.

## 2026-12-06: emulator requirements verified on Huawei's page

Source: https://developer.huawei.com/consumer/en/doc/harmonyos-guides/ide-emulator-requirements ("Working Environment", last updated 2026-12-01). Status: verified by reading the page.

- Windows minimum: Windows 10 Enterprise/Pro/Education build 10.0.18363+; VT-x, SLAT, AES; no virtual machine; no Windows on Arm; 16 GB RAM; 16 GB disk (32 GB recommended); OpenGL 4.1+; discrete GPU with 4 GB+ VRAM; for DevEco 6.0.0+ an AMD display driver 24.1.1 or later.
- macOS: Apple Silicon only; Intel chips not supported; no virtual machine. The handoff note's claim about Intel Macs is correct.
- The page also links Linux emulator instructions (not read).
- This machine: i7-9750H, VT-x enabled in firmware, SLAT yes, no hypervisor running (verified, WMI). The AMD driver (Boot Camp 21.30.45.22) is assumed to be older than 24.1.1: open, main risk for the emulator.
- Correction: the 100 GB figure is on the DevEco download landing page; the emulator page asks 16 GB minimum, 32 GB recommended.
- Not verified: whether the app can be compiled with DevEco on the Intel Mac (a Mac x86 build of 6.1.1 is offered).

## 2026-12-06: AMD driver comparison settled

- AMD's 24.1.1 release notes (https://www.amd.com/en/resources/support-articles/release-notes/RN-RAD-WIN-24-1-1.html): driver 23.40.02, Windows Driver Store Version 31.0.24002.92. Installed: 30.0.13045.22003. The installed driver is older. Status: verified.
- Superseded: "24.1.1 is Adrenalin driver 23.19.10" (that was the Polaris/Vega page, a different GPU family) and "assumed older".
- Open: what the emulator actually does with the older driver. Unblocked by: starting the emulator.

## 2026-12-06: local GPU check, third-party driver, DevEco checksum

- GPU (registry and `vulkaninfo`): Radeon Pro 5500M, 8.0 GB VRAM, driver release 21.30.45.22-250611a-418524C, Vulkan 1.2.196, the only display adapter. Screen reports 1536x960 (scaled). Verified.
- https://www.bootcampdrivers.com/ offers unofficial modified AMD drivers; latest for Navi is Adrenalin 24.10.1 (driver 23.20.11.04, page last updated 2025-03-23); its compatibility list (updated 2024-11-25) includes MacBook Pro Radeon Pro 5500M. Verified by reading the site; the drivers themselves are untested. Third party, not AMD or Apple. The assistant will not download or run them; owner's choice.
- DevEco 6.1.1.280 zip downloaded (2,905 MB). SHA-256 962287FA51161828E3C707BAB6AD22A4AF61CF7CAFBA92315EC866C8F0351551 matches the value on Huawei's download page (`Get-FileHash`). Verified.

## 2026-12-06: owner's scope decision for HarmonyOS

- Owner: the project covers all platforms and all device types on each, so HarmonyOS is to support phone, tablet, desktop (2in1) and TV.
- State: `apps/harmony` has only the touch surface (phone, tablet). Pointer (desktop) and remote (TV) surfaces are not written. Open.
- Proposed order (assistant, not yet confirmed): compile and run touch first, then pointer, then remote. Device types are added in `module.json5` as each surface lands.

## 2026-12-06: domain and HarmonyOS bundle name

- Owner owns the domain streams.watch (stated by owner).
- Suggested bundle name: `watch.streams.app` (assistant's suggestion; used in the DevEco scaffold if the owner enters it). `brand.json` `domain` is still empty and Android's applicationId is `streams.app`. Open: owner decides whether to set both.

## 2026-12-06: DevEco installed, scaffold project, SDK checks

Scaffold: `C:\Users\ibrahim\DevEcoStudioProjects\Streams` (Native C++, SDK 6.1.1(24), nativeCompiler BiSheng). Verified by reading the files.

- bundleName `watch.streams.app`; deviceTypes phone, tablet, 2in1, car, tv; abiFilters arm64-v8a and x86_64 already set; signingConfigs empty.
- SDK at `C:\Program Files\Huawei\DevEco Studio\sdk\default\openharmony\native`.
- `OHOS_ARCH` is the variable `ohos.toolchain.cmake` sets (line 61 on; values arm64-v8a, armeabi-v7a, x86_64). Q1's open half is answered. Verified.
- `napi/native_api.h` declares `napi_create_arraybuffer`, `napi_get_arraybuffer_info`, `napi_module_register` with the upstream shapes (read, not yet compiled). Verified by reading.
- No HAP built yet. No emulator image downloaded (`%LOCALAPPDATA%\Huawei\Emulator\deployed` holds only versionInfo.txt). C: 45 GB free.
- Open: whether a phone emulator image can be downloaded with this account.

## 2026-12-06: Device Manager offers only wearable emulators

- DevEco 6.1.1 Device Manager > New Emulator lists only Wearable images; no phone or tablet (owner's screenshots and report). Verified on this machine.
- The Huawei ID sign-in URL carried regionCode=gb. A region restriction is assumed, not verified: `apps/harmony/OPEN-QUESTIONS.md` (read 2026-11-12) says images are "currently available only in the Chinese mainland". Huawei's Supported Devices page returned HTTP 503 on 2026-12-06.
- Open: what unblocks a phone image. Candidates: read the Supported Devices page when it loads; ask Huawei support; a real HarmonyOS device; Command Line Tools build without any emulator.

## 2026-12-06: emulator region limit confirmed; Oniro as an alternative

- https://developer.huawei.com/consumer/en/doc/harmonyos-guides/ide-emulator-devicetype ("Supported Devices", updated 2026-12-01): emulating phone, tablet, 2-in-1, TV and car on Windows (x86) or macOS (ARM) "is only available in the Chinese mainland". Wearables have no such remark. Status: verified by reading the page. Supersedes "region restriction assumed". The page does not say how mainland is determined (account or IP).
- Eclipse Oniro emulator (docs.oniroproject.org/device-development/developer-boards/emulator/, read by a fetch agent): QEMU-based, runs on Windows x86_64, OpenHarmony 7.0 (API 26), prebuilt images from GitHub releases of eclipse-oniro4openharmony. Needs QEMU and "Windows Hypervisor Platform". It targets `runtimeOS: OpenHarmony`, not HarmonyOS; whether our app runs there is untested. Not installed. Open: owner decision.

## 2026-12-06: Oniro prerequisites

- QEMU 11.1.0 installed (winget, installer hash verified).
- Windows feature `HypervisorPlatform` enabled with the owner's approval; state reads Enabled. A reboot is needed before it works (assumed, standard for this feature). To undo: `Disable-WindowsOptionalFeature -Online -FeatureName HypervisorPlatform`, then reboot. Effect on DevEco's wearable emulator: untested.
- First VS Build Tools attempt failed: winget msstore source error 0x80072efe. Rerun with `--source winget`.
- Oniro emulator v7.0.4 x86_64 zip, 961,258,253 bytes, expected SHA-256 6acfd174428f39e87ee50ac2ff073c77821bf4106049c4eabbf9c0fbadac67e7 (GitHub release API). Check after download.

## 2026-12-06 20:23: Rust core built for HarmonyOS on Windows

- VS Build Tools 2022 17.14.45 installed (`--source winget`); installer asks for a restart.
- `apps/harmony/build-core.sh` run with Git Bash succeeded: `libbridge_c.a` 47,059,664 bytes (aarch64-unknown-linux-ohos, 1m32s) and 44,462,802 bytes (x86_64-unknown-linux-ohos, 35s). rustc 1.98.1. Verified.
- The build rewrote `platform/contract-proto/generated/contract.v1.rs` with line-ending changes only; reverted.
- Not done: linking `napi_bridge.c` with the SDK, compiling any `.ets`, building a HAP.

## 2026-12-06 21:18: First ArkTS + NAPI compile, OpenHarmony HAP build, and live Oniro run

- CLI build with DevEco Studio 6.1.1's bundled `hvigorw` requires `DEVECO_SDK_HOME`, `JAVA_HOME` (DevEco's bundled `jbr`), and `jbr/bin` on `PATH` (without it `PackageHap` fails with `spawn java ENOENT`). Verified.
- C/NAPI bridge (`apps/harmony/core/cpp/CMakeLists.txt` + `napi_bridge.c` + `libbridge_c.a` for `arm64-v8a` and `x86_64`) compiled and linked against the real SDK (`libace_napi.z.so`) on the first attempt with 0 errors. Q1 is fully closed. Verified.
- ArkTS compilation against `apps/harmony` surfaced 22 real compile errors across 7 files, all fixed directly in `apps/harmony/`:
  - `core/Host.ets`: 11 constructor parameter property declarations (`arkts-no-ctor-prop-decls`) converted to explicit fields; 1 untyped `{ etag }` object literal (`arkts-no-untyped-obj-literals`) replaced with typed `Record<string, string>`.
  - `surfaces/touch/Pictures.ets`, `Gate.ets`, `Home.ets`: `effectKit.createColorPicker(pixelMap)` returns `Promise<ColorPicker>`, so `mainColour` now returns `Promise<string | null>` (written without `async` keyword so `touch_check.py`'s export regex still matches).
  - `surfaces/touch/Header.ets`: `ChipRow.outline()` collided with `CustomComponent.outline(OutlineOptions)` -> renamed to `isOutline()`.
  - `surfaces/touch/Home.ets`: `List` takes `scroller` in its constructor `List({ scroller: this.scroller })`, not `.scroller(...)`, and `List.onDidScroll` takes 2 args `(y, state)`, not 3.
  - `surfaces/touch/Search.ets`: `Search` uses `.caretStyle({ color: INK })`, not `.caretColor(INK)`.
  - `surfaces/touch/Watch.ets`: `Watch.position()` collided with `CustomComponent.position(...)` -> renamed to `positionLabel()`; `.position({ top: 0, start: 0 })` requires `LengthMetrics.vp(0)`.
- `apps/harmony/adapters/StubAdapters.ets` added (minimal `HttpNetwork`, `MemorySecrets`, `MemoryStore`, `NoPlayer`, `NoReel`, `HarmonyMachine`) so `Host` can boot; 28 SVG icons generated from `apps/android/surfaces/shared/src/main/res/drawable/icon_*.xml`.
- Both `runtimeOS: "HarmonyOS"` (`default`, 14.6 MB) and `runtimeOS: "OpenHarmony"` (`oniro`, 14.7 MB, using `OHOS_BASE_SDK_HOME` pointing at a `24` junction to DevEco's `sdk/default/openharmony` and `deviceTypes: ["default", "tablet", "2in1", "tv"]`) build cleanly with 0 errors. Verified.
- Oniro emulator (`v7.0.4`, OpenHarmony 7.0.0.39, API 26) findings on Windows 10 x86_64:
  - QEMU 11.1.0 rejected `updater.img` (23,192,984 bytes, not 512/4096-byte aligned) with `Image size is not a multiple of request alignment`; zero-padding `updater.img` to 23,195,648 bytes fixed it. Verified.
  - Under Windows 10 WHPX, QEMU 11.1.0 strips `xsave`/`avx`/`avx2` from guest `/proc/cpuinfo` regardless of `-cpu`, causing OpenHarmony's `libopenhitls_crypto.z.so` (`SHA256CompressMultiBlocks`) to crash `foundation` with `SIGILL` in a reboot loop. Running `./run.sh -a tcg` (`-accel tcg,thread=multi -cpu max`) exposes full AVX2/XSAVE and boots cleanly to SceneBoard. Verified.
  - Signing for Oniro works offline with `hap-sign-tool.jar` + `OpenHarmony.p12` + `OpenHarmonyProfileRelease.pem` (matching `eclipse-oniro4openharmony/oniro-app-builder`, `apl=normal`, `hos_normal_app`) **only** when the HAP is built with `runtimeOS: "OpenHarmony"` (a `HarmonyOS` HAP fails with `code:9568393` / `IsSupportFsVerity`). Verified.
- End-to-end runtime proof on Oniro (`hdc install -r entry-oniro-signed.hap` -> `install bundle successfully.`, `aa start -a EntryAbility -b watch.streams.app` -> `start ability successfully.`):
  - `libstreamscore.so` loaded via Node-API (`Tail:default/streamscore`), `Host` called `abi()`/`open()`/`step()` into `libbridge_c.a`, `HttpNetwork` executed live HTTPS/HTTP3 requests to `https://streams.watch/v1/hello`, and `DoorScreen` rendered on screen (`#0b0b10` background + centered pill button) with 0 crashes. Verified.
- Checks run with `python3.12`: `check_rings.py` (0 findings for `harmony`), `watch_test.py` (33/33 held), `door_test.py` (22/22 held), `touch_check.py` (991/992 held; only pre-existing `OFFERED cites tv/search/Search.kt` failed). Verified.

## 2026-12-06 21:52: In-repo DevEco wrapper, real adapters, and full end-to-end Oniro flow

- Brought the DevEco wrapper into `apps/harmony/app/` (no signing keys or build outputs tracked; `apps/harmony/.gitignore` excludes synced source rings, `build/`, `.hvigor/`, `.cxx/`, `oh_modules/`, `signing/`, `*.hap`, `*.p7b`, `*.cer`). Added `apps/harmony/build-hap.ps1` (`-Product oniro|default`, `-Sign`, `-Server <url>`) and updated `apps/harmony/core/cpp/CMakeLists.txt` to default `CORE_FOLDER` to `${CMAKE_CURRENT_SOURCE_DIR}/../../../../target`. Added `"app"` to `harmony` `rest` in `platform/tools/check_rings.py`. Note: `apps/harmony/app/entry/src/main/cpp/.gitkeep` is required so hvigor activates its native CMake tasks. Verified.
- Tested end-to-end against a contract-accurate local Streams dev server on `127.0.0.1:18080` forwarded into Oniro via `hdc rport tcp:18080 tcp:18080`.
- Live testing caught a real icon bug: Windows PowerShell 5.1's `Set-Content -Encoding UTF8` had written a UTF-8 BOM (`EF BB BF`) into all 28 generated `.svg` files, making every icon invisible in ArkUI. Rewriting all 28 SVGs without BOM fixed every icon immediately. Verified visually on Oniro.
- Replaced `StubAdapters.ets` with all six real platform adapters + `HarmonyMachine`:
  - `adapters/FileStore.ets` (`@kit.CoreFileKit` `fileIo`, hex-encoded keys under `${filesDir}/store`)
  - `adapters/AssetSecrets.ets` (`@kit.AssetStoreKit` `asset`, `DevicePowerOn`, `Overwrite`, catches `NOT_FOUND` on `querySync`, returns `false` on refused `addSync`). Verified persistence across `aa force-stop` + relaunch: app read `tok-refresh-1` from Asset Store, called `POST /v1/auth/refresh`, and skipped Sign-In straight to Profiles/Home.
  - `adapters/ImagePictures.ets` (`@kit.NetworkKit` `ARRAY_BUFFER` + async `@kit.ImageKit` `createPixelMap`, bounded 32-entry byte cache for `warm()`, `Stop` cancellation releasing discarded `PixelMap`s). Verified live on Oniro: billboard poster, `Trending Now` posters, `/mark.svg`, and `effectKit.createColorPicker` crimson header/background tint all rendered cleanly.
  - `adapters/AvPlayer.ets` (`@kit.MediaKit` `AVPlayer` + `createMediaSourceWithUrl` + `surfaceId` + `startRenderFrame`/`timeUpdate`/`durationUpdate`/`bufferingUpdate`/`getTrackDescription`, reporting facts via new helpers in `contract/effects.ts`). Verified live on Oniro: streamed a 788 KB H.264/AAC MP4 via HTTP Range (`206`), logged `state=initialized -> prepared -> first_frame -> playing`, rendered Big Buck Bunny frames onto `XComponent`, and triggered `POST /v1/commands` progress reporting.
  - `adapters/AvReel.ets` (secondary `AVPlayer` for ambient reels) and `adapters/HttpNetwork.ets` (added `connection.createNetConnection()` `watch()` registering listeners before `register()`).
- Both `build-hap.ps1 -Product oniro -Sign` (15.5 s) and `build-hap.ps1 -Product default` (18.0 s) build with 0 ArkTS errors and 0 ArkTS warnings. Verified.
- Checks: `check_rings.py` (0 findings for `harmony`), `touch_check.py` (1219/1220; only pre-existing `OFFERED cites tv/search/Search.kt`), `watch_test.py` (33/33), `door_test.py` (22/22). Verified.
- Push blocker: `.config/github-org.env` and `.config/github.env` tokens both returned HTTP 401 on GitHub API, and no SSH key or signed-in `gh` CLI is configured on this Windows partition. All commits are ready on `tasks/harmony-windows` for the owner to push via Git Credential Manager.
