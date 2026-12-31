# xbox

The Xbox app. A controller gives four directions and a select, so Xbox draws the same grammar as a
television: this is a **remote** surface. The core is native code here.

Every measured figure below comes from the Netflix reference folder in the project's notes, which
sits outside this repository; paths like `netflix-reference/tv/...` are inside that folder.

Status: `host/` (the C++ side of the core boundary, with a test that drives it), `wire/` (the
schema-table protobuf reader and encoder generated from `platform/tools/xbox_wire.py`, with zero
hand-numbered fields), `app/` (the plain C++20 app controller owning the native Rust core bridge,
every screen state machine, per-page focus memory, back stack, timers, and interface words, with no
Windows headers), `surfaces/remote/` (the input grammar, the drawing numbers, the reading of the
contract into pages, notifications, search, help, settings, gate, and the player, and all ten key
maps -- each with a test), `scene/` (the platform-free C++20 draw-command layer, shared TV parts,
and every screen from door to player and offline/problem states -- each with a test), `assets/`
(bundled variable `Inter` font), `preview/` (a macOS-only CoreGraphics/CoreText PNG renderer,
side-by-side comparison sheet composer, and the live proof host `mac_host` running the real `App` +
`CoreWireBridge` + `libbridge_c.a` against a real HTTP server), and `windows/` (the thin UWP host
`app.cpp`, Direct2D 1.1 + DirectWrite + WIC painter with bundled `Inter` and brand mark vectors,
DXGI swap chain, gamepad/remote input bridge, async C++/WinRT ports, `Package.appxmanifest.in`, and
`CMakeLists.txt`). **Important:** `apps/xbox/windows/` has **not been compiled or run on Windows or
an Xbox here** because no Windows SDK or MSVC toolchain exists on this Mac; every test that does not
need Windows runs locally with `./apps/xbox/check.sh`.

The C++ contract that earlier versions of this file called the blocker is not one any more.
`platform/contract/generated/types/Contract.hpp` is generated and this surface reads it directly, so
there is no equivalent here of the Kotlin seam the Android television surface cannot do without.

The core cross-compiles for Windows from macOS, which was the one architectural question this
folder carried. See [The core on Xbox](#the-core-on-xbox).

The root README's status table still groups this folder with the ones that hold a README and nothing
else; that line is now wrong and it is not owned here.

Part of an open video platform.

## What this file said before, and why it was wrong

> A small shell that runs the television app on Xbox through WebView2.

Wrong twice, as of 2026-11-11.

* The television app it meant is `apps/tv`, a page served from the server. Work on it stopped on
  2026-11-07 when the owner decided every platform gets a binary app (project note 179). Xbox was
  defined in terms of a surface that is no longer the product.
* WebAssembly is allowed only where the one open runtime of a platform is a web engine - Tizen,
  webOS, Vizio and the web app (owner, 2026-11-11). Xbox takes native code, so the core here is the
  same static library the Android and Apple families link, not `core.wasm`.

Project note 167 (2026-11-06) also carries "Xbox needs one small shell" and `apps/xbox` against a
WebView2 line. Both readings are superseded by the two decisions above.

## The surface is remote

A remote surface speaks six words. They already exist, as `Word` in
`apps/android/surfaces/tv/src/main/kotlin/streams/tv/app/Remote.kt:22`, and Xbox adds no seventh:

| Word | Gamepad | Xbox remote control |
|---|---|---|
| UP, DOWN, LEFT, RIGHT | D-pad, and the left stick | D-pad |
| OK | A | Select |
| BACK | B | Back |

Verified on Microsoft's own mapping table: arrow keys map to the D-pad and the left stick, Spacebar
and Enter map to A/Select, and Escape maps to B/Back. X and Y, both sticks, both triggers and both
bumpers are listed for the gamepad and **not** for the remote control, so nothing a viewer needs can
hang on them. Source: [Gamepad and remote control
interactions](https://learn.microsoft.com/en-us/windows/uwp/ui-input/gamepad-and-remote-interactions),
read 2026-11-11.

That table is the whole mapping and it is now code: `surfaces/remote/remote.h`, with 39 checks in
`surfaces/remote/remote_test.cpp` that run on any machine. Three things make a controller different
from a television remote, and all three live in that one file rather than in any screen:

* **A controller is polled, a remote is delivered.** A television remote arrives as key events and
  the system repeats a held key. A gamepad is read as a state each frame with nothing behind it, so
  a held direction has to be counted in the surface (`Repeat`). Its two numbers, 500 ms before the
  first repeat and 120 ms between, are **not measured** - see open item 6.
* **A controller has a second way to say the four directions**: the left stick, which is analogue
  and never reports zero at rest. A dead zone decides when a push counts, and it has to be left
  before it counts again or a resting hand walks the screen. The dead zone is
  `XINPUT_GAMEPAD_LEFT_THUMB_DEADZONE`, 7849 of a 32767 axis, read as a circle rather than per axis
  as Microsoft recommends. Source: [Getting started with
  XInput](https://learn.microsoft.com/en-us/windows/win32/xinput/getting-started-with-xinput)
  (`ms.date` 2025-07-14, read 2026-11-12). The 5000 it must fall back under is our choice.
* **A controller has eight buttons the Xbox remote control has not**: X, Y, both sticks' own
  buttons, both bumpers, View and Menu. None of them says a word, because a screen that needed one
  would not work for a viewer holding the remote. The code answers "no word" for each by name, and
  the test checks all eight.

One trap, recorded because the names collide: the pad's own button at bit `0x0020` is called `BACK`
in `xinput.h` and `View` on the controller, and it is **not** our BACK word. BACK is B, bit
`0x2000`. The bitmasks are verified from [the XINPUT_GAMEPAD
reference](https://learn.microsoft.com/en-us/windows/win32/api/xinput/ns-xinput-xinput_gamepad)
(`ms.date` 2018-12-05, read 2026-11-12), which is the one button layout Microsoft writes down with
numbers; GameInput's and WinRT's own flag values are not written down here, because neither is
reachable from this machine and neither will be guessed.

Two platform facts decide how that surface is built, rather than how it looks:

* **Mouse mode is on by default** for XAML and hosted web apps on Xbox. Microsoft: "For both XAML
  and hosted web apps running on Xbox One, mouse mode is turned on by default for the entire app. It
  is highly recommended that you turn this off and optimize your app for XY navigation", by setting
  `Application.RequiresPointerMode = WhenRequested`. A host that forgets this ships a pointer surface
  on a console, which is the opposite of the decision above.
* **Back is the app's own job.** When the app handles neither `KeyDown` nor `KeyUp` for B,
  `SystemNavigationManager.BackRequested` fires, and Microsoft's own words are "which should result
  in back navigation within the app. However, you have to implement this yourself". So the measured
  Netflix behaviour is reachable on Xbox: four consecutive `BACK` presses on a television never left
  Netflix (verified, n=4, `netflix-reference/tv/00-netflix-on-the-tv-measured.md` section 7), and the
  way out is a menu line. Gap 7 in `netflix-reference/00-gaps.md` records that our own television
  surface leaves the app on Back from Home and that whether it should is **open**.

### The numbers this surface holds

Not restated here, because they are measured elsewhere and one of our surfaces is already scored
against them. A remote surface for Xbox is held to the same figures as `apps/android/surfaces/tv`,
which gap 9 of `netflix-reference/00-gaps.md` scores against Netflix line by line. That scoring is
not a match: its own heading reads "TV geometry: five small misses, all under 1.2% except the bar",
and the misses are gutter 17 against our 19, the top bar 53 px against 64, a 2 line synopsis against
3, and the first tab label at x 642 against 609. The four figures that govern the grammar rather
than the decoration:

* The focused row is pinned to a fixed band, y 199-708 of 1080, in 24 of 24 sampled frames. The
  content scrolls under it and focus never walks down the screen.
* A closed tile is a 311 x 505 portrait poster; the same tile focused is a 906 x 510 landscape still,
  2.91x the width at the same height. Two assets per title per row, not one image scaled.
* Tile pitch 328, gutter 17, so 5.85 closed tiles cross the screen. A Top 10 row keeps the 311 tile
  and widens the gutter to 146.
* While a tab loads the body is pure black for 1.1 to 4.7 s, with the top bar standing and the
  destination tab already lit. No skeleton, no held content.

Source for all four: `netflix-reference/tv/00-netflix-on-the-tv-measured.md`, sections 6b, 5 and 10,
measured 2026-11-11.

One figure that is **not** measured on a television, and an earlier draft of this file put it in the
list above as though it were. Netflix's **web** card carries no text at all - `<img alt=""
height="192" width="342" class="standard-card tracked-card">` - with titles and badges composited
into the artwork server side. That is gap 4 of `netflix-reference/00-gaps.md` (line 84), whose own
evidence is the web section, "What surprised me" item 2 (`netflix-reference/web/README.md:234`). The
TV note records the opposite for the one Home row it measured: "Each tile is a word or a show logo
on a dark rounded rectangle - no artwork at all" (section 6). So whether a remote surface's cards
carry text is open, and nothing here settles it from a TV measurement.

Xbox would add one piece of arithmetic to those four, **if** it goes the XAML route. The console
renders at 1920 x 1080 whatever the television is, and scales a XAML app 200% by default, so a XAML
layout is designed at 960 x 540 effective pixels and every measured figure above halves. Source:
[Designing for Xbox and
TV](https://learn.microsoft.com/en-us/windows/apps/design/devices/designing-for-tv), read
2026-11-11. The halving is a property of XAML's scale, not of the console: on Win32 with the Game
Development Kit there is no XAML scale and the figures stand as measured. Open item 1 below is the
one that decides which, so until it is answered neither form of the arithmetic is settled.

## What an Xbox application is, for a developer in this position

Read on Microsoft Learn on 2026-11-11. Each line says where it came from, because four of these
pages now sit under `previous-versions` with `is_archived` set and `NOINDEX`: the UWP on Xbox doc set
is archived, while the FAQ (updated 2026-01-14) and the gamepad page (updated 2026-03-04) are live.

| Verified | Source |
|---|---|
| x64 only: "All apps and games must target the x64 architecture in order to be developed or submitted to the store for Xbox", and "Xbox no longer supports x86 app development or x86 app submissions to the store" | [system resources](https://learn.microsoft.com/windows/uwp/xbox-apps/system-resource-allocation) (archived), [FAQ](https://learn.microsoft.com/windows/uwp/xbox-apps/frequently-asked-questions) |
| An app gets **1 GB** of memory in the foreground, 128 MB in the background, a share of 2 to 4 CPU cores and a share of 45% of the GPU. A game gets 5 GB, 4 exclusive cores and the whole GPU. On Series X\|S an app gets DirectX 11 and 12 at feature level 11.0 | system resources (archived) |
| Apps are still publishable: "You can publish apps through Partner Center if you have a developer account. UWP apps created and tested on a retail Xbox One console will go through the same ingestion, review, and publication process that Windows conducts today, with additional reviews to meet today's Xbox One standards" | FAQ |
| UWP **games** are not: "UWP based games are no longer accepted in the Xbox Store. Please use the ID@XBOX program" | FAQ |
| Developer Mode runs on any retail console, through the Xbox Dev Mode app in the Store, with an activation code entered in Partner Center at `partner.microsoft.com/xboxconfig/devices`. It needs a registered Partner Center app developer account, and "You have a limited number of activations associated with your account" | [Developer Mode activation](https://learn.microsoft.com/windows/uwp/xbox-apps/devkit-activation) (archived) |
| In Developer Mode "you cannot play retail games or run retail apps". The console switches both ways | Developer Mode activation (archived) |
| A Dev Mode pass does not prove a retail pass: "the package contents are encrypted on an Xbox in retail mode, but not in Dev Mode. As a result, the app may appear to work as expected during development and testing, but then fail once it has been published and then installed to a retail Xbox" | [known issues](https://learn.microsoft.com/windows/uwp/xbox-apps/known-issues) (archived) |
| UWP apps on Xbox may not bind ports 57344 to 65535; traffic can be dropped silently. Use port 0, or 1025 to 49151 | known issues (archived) |
| Rust has six `*-uwp-windows-*` targets and all six are **tier 3**: not built or tested by the project, "may or may not work", no official builds. `x86_64-pc-windows-msvc` is tier 1 | [platform support](https://doc.rust-lang.org/nightly/rustc/platform-support.html) |
| Our C bridge needs `std`: `platform/bridges/c/src/lib.rs:3` uses `std::panic::catch_unwind` to turn a panic into status 2. The core and the offline layer are both `no_std` | read in this tree |

Read again on 2026-11-12, because the two routes below were the decision this folder waited on and
three of the lines above were softer than the evidence allows:

| Verified, 2026-11-12 | Source |
|---|---|
| **A developer account costs nothing.** "With the new onboarding experience, there are **no registration fees** for either account type, so you can create your developer account and start publishing at no cost." Individual onboarding needs a personal Microsoft account and identity verification with a government-issued ID and a selfie, and the only entry point for the free flow is `storedeveloper.microsoft.com` | [Open a developer account](https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/open-a-developer-account), `ms.date` and `updated_at` both 2026-10-29, live page |
| **UWP is supported and frozen.** "Although still supported, UWP is not under active development." Microsoft recommends the Windows App SDK and WinUI for new Windows apps. The same page still names Xbox among the device families one submission reaches | [What's a UWP app?](https://learn.microsoft.com/en-us/windows/uwp/get-started/universal-application-platform-guide), `ms.date` 2024-08-21, `updated_at` 2026-04-09, live page, `ROBOTS: INDEX, FOLLOW` |
| **The GDK route to a console is closed to anyone outside a managed programme.** The public GDK on GitHub carries the *common* tools only; console work needs the Xbox Extensions (GDKX), which are "only available under confidential license within an NDA Xbox program", ID@Xbox being the example given, and the Xbox graphics driver and the DirectX 12 shader compiler for Xbox are among what the public package lacks | [Public GDK](https://github.com/microsoft/GDK) README, read 2026-11-12 |
| The same, from Microsoft's own docs: secure Xbox downloads "require that you are part of an organization that has been onboarded as an Xbox development partner, and that you or your employer has a valid Microsoft Game Development Kit (GDK) Agreement", access is managed through a Partner Center account with a Microsoft Entra tenant, and "Personal Microsoft accounts (MSAs) are no longer supported for access at this time" | [Access GDK development resources](https://learn.microsoft.com/en-us/gaming/gdk/docs/gdk-dev/development-downloads/access-resources), `updated_at` 2026-05-12, live, monikers `gdk-2510`/`gdk-2604`/`gdk-2610` |
| The GDK doc set is current, not archived: its input FAQ carries `ms.date` 2026-10-29 and `updated_at` 2026-11-04, and names the October 2026 GDK (2610) runtime. So the GDK is alive and the barrier is the licence, not the age of the route | [GameInput FAQ](https://learn.microsoft.com/en-us/gaming/gdk/docs/features/common/input/overviews/input-faq) |
| **The Rust core cross-compiles for Windows from this Mac.** `x86_64-pc-windows-msvc` is a tier 1 target, `rustup target add` installs it with no Visual Studio, and a `staticlib` needs no linker because `rustc` writes the archive itself | run in this tree, see below |

| Not verified, and what would settle it |
|---|
| **Whether a retail Xbox forbids dynamic code generation.** No Microsoft page read here says so for Xbox. The nearest documented fact is about .NET: runtime code generation fails under the .NET Native toolchain. Settled by the Xbox Requirements set that comes with Partner Center or ID@Xbox onboarding, or by a retail install of a package carrying a code generating runtime. It changes nothing here: the owner's rule already keeps WebAssembly off Xbox, so no engine of ours needs to generate code at run time. |
| **Whether a new app submission can select the Xbox device family without separate approval, and whether an individual account is accepted for a media app.** The FAQ says apps go through the Windows process "with additional reviews to meet today's Xbox One standards" and does not say what those reviews are. Settled by a Partner Center account and one submission attempt. |
| ~~**The registration fee.**~~ Settled on 2026-11-12: there is none. See the row above. |
| **Whether WebView2 on Xbox is open to any UWP app.** The announcement says only "WebView2 is now available on Xbox too!" and names no programme or eligibility. Reported elsewhere as UWP only, with no GDK path. Moot for the core under the owner's rule, and it still decides whether a WebView2 shell is available at all. |
| **Whether `std` on a Windows target survives the app container.** The tier 3 `x86_64-uwp-windows-msvc` target exists because the app container forbids part of Win32, and tier 3 means nobody tests it. Settled by a Windows machine with Visual Studio and the Windows SDK, building `bridge-c` for both targets and running the certification kit over the package. |
| **Whether 1 GB holds the artwork.** Netflix pulled 2.17 MB over 15.2 s before its first screen settled and spent 288 kB of GPU texture per focus step on the profile gate, measured on a Google TV Streamer, not on an Xbox. Two assets per tile against a 1 GB ceiling is a number to measure, not to assume. Settled by a console. |

There is no console here and no Microsoft developer account, so nothing in the second table was
attempted on hardware. What changed on 2026-11-12 is the cost of the account: it is nothing, so the
route to a retail console in Developer Mode is gated on identity verification and a console, not on
a fee or a programme. Developer Mode's own page is archived (`ms.date` 2023-09-23, `updated_at`
2024-10-30, canonical under `previous-versions`), and it is still the only documented way to run
your own code on a console you bought in a shop.

## The core on Xbox

`host/` is the only code in this folder. It is the same boundary every native family crosses - six C
functions carrying UTF-8 JSON, described in `platform/bridges/README.md` - written once for C++:

| File | What it does |
|---|---|
| `host/core_host.h` | `streams::Core`: open, step, close, and the four statuses by name |
| `host/core_host.cpp` | the boundary. Out bytes are copied once and handed straight back to `core_free` |
| `host/smoke_test.cpp` | 11 checks that drive a real core through that class. Not run by CI |
| `surfaces/remote/remote.h` | the six words, the button mapping, the stick's dead zone, the repeat clock |
| `surfaces/remote/remote.cpp` | that grammar. No WinRT, no core, no screen: a mask and two axes in, words out |
| `surfaces/remote/remote_test.cpp` | 39 checks over all of it. Not run by CI |
| `surfaces/remote/paint.h` | the drawing numbers: the reference scale, the brand's colours and corners, Microsoft's TV-safe band, the easing curve and the 320 ms rise |
| `surfaces/remote/paint.cpp` | that arithmetic. No WinRT, no Win2D, no screen |
| `surfaces/remote/paint_test.cpp` | 68 checks: six held against `brand.json` itself, four against `reference/netflix-on-the-tv.md`. Not run by CI |
| `surfaces/remote/place.h` | a page of rows flattened, where the remote is on it, and the tile each row was left on |
| `surfaces/remote/place.cpp` | that state machine. The key map branch for branch, and in the same order |
| `surfaces/remote/place_test.cpp` | 82 checks, scripted key sequences. Not run by CI |
| `surfaces/remote/reading.h` | reading `Contract.hpp` into that page, notifications, search, help, settings, gate, and the player: which rows a page may draw, which picture goes where, `TimeWindow` and `PlayView`, the flattening |
| `surfaces/remote/reading.cpp` | that reading. No seam, because C++ needs none |
| `surfaces/remote/reading_test.cpp` | 59 checks, held against the contract's own fixtures. Not run by CI |
| `surfaces/remote/title.h` | a title's three pages: the menu and the reactions, the seasons and their episodes, the grid of titles like it |
| `surfaces/remote/title.cpp` | that state machine, and what Play asks for on each of its three branches |
| `surfaces/remote/title_test.cpp` | 92 checks, scripted key sequences. Not run by CI |
| `surfaces/remote/gate.h` | the profile gate: the column, the pencil, the lock panel, and the profile editor and adder |
| `surfaces/remote/gate.cpp` | that state machine. The digits are held only until they have been read once |
| `surfaces/remote/gate_test.cpp` | 90 checks, scripted key sequences. Not run by CI |
| `surfaces/remote/help.h` | get help, the help centre, article/policy reading, and problem screens |
| `surfaces/remote/help.cpp` | those state machines and `strings/*.json` key lookup |
| `surfaces/remote/help_test.cpp` | 79 checks, held against `strings/en.json`. Not run by CI |
| `surfaces/remote/settings.h` | settings: the seven sections, subtitle preview specification, language grid, and confirm prompts |
| `surfaces/remote/settings.cpp` | that state machine, timestamp formatter, and `strings/*.json` lookup |
| `surfaces/remote/settings_test.cpp` | 55 checks, held against `strings/en.json`. Not run by CI |
| `surfaces/remote/notifications.h` | notifications: single focus column kept by notice id, scroll, read-ahead reach, and `NoticeKind` keys |
| `surfaces/remote/notifications.cpp` | that state machine and polite live-region speech formatting |
| `surfaces/remote/notifications_test.cpp` | 28 checks, held against `strings/en.json`. Not run by CI |
| `surfaces/remote/search.h` | search and its seven-across `LetterGrid`: UTF-8 / Hangul Jamo composition, RTL mirroring, `/v1/search/suggest`, genres, and 4-across poster results |
| `surfaces/remote/search.cpp` | those state machines and generation-guarded suggestion/result landing |
| `surfaces/remote/search_test.cpp` | 40 checks, held against `strings/en.json`. Not run by CI |
| `surfaces/remote/keys.h` | the keyboard four screens share: the grid, its ragged fourth row, the shift and the two other pages, and what each key types |
| `surfaces/remote/keys.cpp` | that state machine. One home for "which key is the remote on", which is the half of the television's defect the television still has |
| `surfaces/remote/keys_test.cpp` | 78 checks. Scripted sequences, and then every stop of the keyboard walked from every stop in all four directions. Not run by CI |
| `surfaces/remote/door.h` | the door: the landing with its showreel card and its trending titles, and the sign in screen with its two ways in |
| `surfaces/remote/door.cpp` | those two state machines, and the keyboard under one of the two ways |
| `surfaces/remote/door_test.cpp` | 99 checks, scripted key sequences. Not run by CI |
| `surfaces/remote/watch.h` | the player: `TimeWindow` skip marks (`player.skip_intro`, `player.skip_recap`, `player.next`), the transport bar, the top controls, the rating pills, the still-watching prompt, and the audio/subtitle strip and full panel |
| `surfaces/remote/watch.cpp` | that state machine, and its `strings/*.json` key lookup |
| `surfaces/remote/watch_test.cpp` | 73 checks, held against `strings/en.json`. Not run by CI |
| `check.sh` | builds and runs all fourteen tests on whatever machine this is |

It holds no rules, exactly as `apps/android/core/src/main/cpp/bridge.c` holds none for Java.

Ran on this machine, 2026-11-16, x86_64 macOS 25.6.0, rustc 1.98.1:

    ./apps/xbox/check.sh

Fourteen suites, 901 checks, with no compiler warnings under `-Wall -Wextra`: the input
grammar (39), the drawing numbers against `brand.json` and the television reference (76), where the
remote goes on a page of rows and where a row opens when it comes back (82), where it goes on a
title's own three pages (92), the profile gate with its lock panel and editor/adder (90), get help
and the help centre against `strings/en.json` (79), settings against `strings/en.json` (55),
notifications against `strings/en.json` (28), search and its seven-across letter grid against
`strings/en.json` (40), the keyboard (78), the door (99), the player and its `TimeWindow` skip
marks against `strings/en.json` (73), the reading of the contract's own fixtures into pages,
notifications, search, help, settings, gate, and the player (59), and the core boundary (11). That
proves the C++ side of the boundary, the config shape a console sends (`"class":"box"`,
`"form":"tv"`), the whole input grammar, every number a painter needs before Windows is involved,
six key maps, and that a C++ surface reads the contract with nothing between it and the generated
header. It proves nothing about Xbox.

One of those checks is not a scripted sequence and is the reason the keyboard was worth doing
carefully. The Android television's keyboard had a **reachable crash**: its fourth row is two
letters short on two of its three pages, so a remote that came down the right hand edge stood on a
column with no key, and the next press asked a list for a key that was not there. Eleven presses
from where the keyboard opens, on all four screens that draw one, and it closed the sign in screen
under a viewer typing a password. It was found by a person walking the keyboard and not by any
test. So this port's keyboard is not checked by walking the path that broke: `keys_test.cpp` walks
**every stop from every stop**, breadth first over the three pages, the two cases, the six rows and
the ten columns -- 360 stops, 1,440 presses of the four directions, 2,160 presses in all -- and
asserts that no move leaves the grid, that every stop has a key under it before and after the
press, and that at each of the four stops standing on an empty column the remote is held by the
last key of that row. A fourth row that grew shorter again, a span that stopped covering a column,
or a fourth page with a short line in it cannot pass it.

**CI never runs it.** The root `./check` is the whole of CI and it carries no C++ compiler and no C++
test runner, and `platform/tools/check_rings.py` has no `xbox` family, so these tests run only when
someone types `./apps/xbox/check.sh`. They will go stale silently the first time the C ABI, the
core's config shape, the brand or the contract moves. `check.sh` exists so that it is one command
rather than five, which is as
far as this folder can take it: registering it in `./check`, behind a "no C++ toolchain, not run"
line like `check_types.py` already prints for a missing compiler, belongs to whoever owns that file.

### The Windows library, built on a Mac

This file said on 2026-11-11 that the Windows build "needs a Windows machine with the MSVC
toolchain". That was wrong, and it was the sentence that made this folder look blocked. A
`staticlib` is a bag of object files with an index: `rustc` writes the archive itself and never
calls a linker, so no `link.exe`, no Visual Studio and no Windows SDK are needed to produce one.

Run on this machine, 2026-11-12, x86_64 macOS 25.6.0, rustc 1.98.1:

    rustup target add x86_64-pc-windows-msvc
    cargo build --locked --profile native -p bridge-c --target x86_64-pc-windows-msvc

`target/x86_64-pc-windows-msvc/native/bridge_c.lib`, 24,544,044 bytes, 313 archive members of which
306 carry the COFF machine word `0x8664`, which is `IMAGE_FILE_MACHINE_AMD64`. All six C functions
are present and global: `core_abi`, `core_alloc`, `core_free`, `core_open`, `core_step`,
`core_close`. The archive names `ucrt`, `api-ms-win-core-synch-l1-2-0`, `bcryptprimitives` and
`kernel32`, which is the Windows that `std` wants under it.

So the core is ready for Xbox before Xbox is ready for us. Three things that library does **not**
prove, and must not be read as proving:

* **It has never been linked.** Linking an executable is where `link.exe`, the Windows SDK and the
  Xbox libraries come in. A library that assembles is not a library that links.
* **Those four imports may not all be allowed in an app container.** A UWP app runs in one and only
  a subset of Win32 is reachable; the archived [API Sets for UWP
  apps](https://learn.microsoft.com/en-us/previous-versions/mt186421%28v=vs.85%29) list is what
  settles which, and the tier 3 `x86_64-uwp-windows-msvc` target exists precisely because of this.
  Open item 7.
* **x64 is right, and that is checked**: Xbox is x64 only (see the table above), and this is the x64
  target.

`x86_64-pc-windows-gnu` was not attempted. It would need mingw-w64, which is not installed and
cannot be installed here, and the Xbox toolchain is MSVC, so the gnu target would prove the wrong
thing.

## Video on the screen, and a controller read

The two things an app must do that a core cannot. Both are WinRT, and both are therefore the first
work in this folder that cannot even be *compiled* here.

| What | How, on the UWP route | State |
|---|---|---|
| A controller read | `Windows.Gaming.Input.Gamepad`, or the key events Microsoft's own mapping table describes, where the D-pad and left stick arrive as arrow keys, A as Spacebar or Enter and B as Escape | verified that the mapping exists (the gamepad page, read 2026-11-11); the flag values are not written down here |
| Video on the screen | `Windows.Media.Playback.MediaPlayer`, rendered by `MediaPlayerElement` in XAML, or in **frame server mode** - `IsVideoFrameServerEnabled`, then `CopyFrameToVideoSurface` into an `IDirect3DSurface` - which is the route for an app that presents its own frames with DirectX rather than hosting XAML | verified |
| The GPU underneath | An app, not a game, gets DirectX 11 and 12 at feature level 11.0 on Series X\|S, 1 GB of memory, 2 to 4 shared cores and 45% of the GPU | verified, from the archived system resources page |

Source for the player: [Play audio and video with
MediaPlayer](https://learn.microsoft.com/en-us/windows/apps/develop/media-playback/play-audio-and-video-with-mediaplayer),
`ms.date` 2026-08-23, `updated_at` 2026-08-27, read 2026-11-12. Noted because it matters: the UWP
address for that article now answers with the WinUI one, so Microsoft has folded the UWP media
documentation into the Windows App SDK set. `Windows.Media.Playback.MediaPlayer` is still a WinRT
class and still reachable from C++/WinRT; the article's examples are C#.

On the GDK route the input API is GameInput, which is "available on XBOX ... Windows 10 (version
19H1/May 2019 update and later)" and ships in the `Microsoft.GameInput` NuGet package, with the
runtime inside the Game OS image on console (GameInput FAQ, `ms.date` 2026-10-29). It is noted for
completeness only: that route is behind the licence wall in open item 1.

### Where hardware becomes necessary

Seven steps from here to an Xbox app, and the ladder is worth reading because the first four need no
Xbox at all:

| Step | Needs | State |
|---|---|---|
| 1. The core as a Windows x64 static library | nothing but this Mac | **done**, 2026-11-12 |
| 2. The remote's input grammar | nothing but a C++ compiler | **done**, 39 checks |
| 3. The contract as C++ types | a `cpp.rs` in `platform/contract/gen` | **done**: `cpp.rs` is in the generator and `Contract.hpp` is on disk |
| 4. What a screen decides before it draws: which rows a page may draw, where the remote is on a page, on a title and on the gate, what OK chooses, what the contract says | nothing but a C++ compiler | **done**, 2026-11-13. Run `./apps/xbox/check.sh` for the count |
| 4b. The drawing itself: every Win2D call | **a Windows machine** | blocked, no console needed |
| 5. The five ports as WinRT adapters: network, secrets, store, player, reel | **a Windows machine** with Visual Studio, the Windows SDK and the C++/WinRT projection. Not a console - the headers do not exist on macOS and cannot be installed here | hardware wall 1 |
| 6. Run it, see it, measure it | **a retail Xbox** in Developer Mode, plus a free developer account with identity verification. One activation of a limited number | hardware wall 2 |
| 7. Publish it | a Store submission, plus the unnamed "additional reviews to meet today's Xbox One standards" | open, unquantified |

So the honest line is between 4 and 4b, and it is a Windows machine rather than a console. Note 223
put that line between 4 and 5 and called steps 3 and 4 the largest piece of remaining work; both are
done as of 2026-11-13 and the largest piece left is the drawing, which cannot start here.

## Folder shape

| Folder | State |
|---|---|
| `host/` | written and tested. The core C ABI boundary (`core_host.{h,cpp}`, `smoke_test.cpp`) |
| `wire/` | written and tested. Table-driven protobuf reader and encoder (`proto_tables.hpp`, `proto_reader.{h,cpp}`, `proto_codec.{h,cpp}`, `proto_codec_test.cpp`) with zero hand-numbered fields |
| `app/` | written and tested. Plain C++20 app controller (`protocol.h`, `app.{h,cpp}`, `core_wire_bridge.{h,cpp}`, `app_test.cpp`) owning the native Rust core, screens, back stack, timers, and words (no Windows headers) |
| `surfaces/remote/` | written and tested. The input grammar, the drawing numbers, the reading of the contract, and the key maps of all ten screens and shared parts |
| `scene/` | written and tested. Platform-free C++20 draw-command layer and every screen (door, profile gate with editor/adder, browse + billboard + open row + profile menu, title page + more like this + reminder, episodes, search, notifications, settings, help, player, waiting/empty/problem/lost), verified visually against Android TV captures |
| `assets/` | bundled variable `Inter` TrueType font (`inter.ttf`, 120 KB), loaded by both `mac_painter` and `d2d_painter` |
| `preview/` | written and tested (macOS only). CoreGraphics/CoreText/ImageIO painter (`mac_painter`), comparison sheet generator (`render_sheets`), and live proof host (`mac_host` + `run_demo_journey.sh`) driving the real `App` + `CoreWireBridge` + `libbridge_c.a` against a live HTTP demo server |
| `windows/` | written against Microsoft's UWP/Direct2D/DirectWrite/WIC/C++/WinRT documentation (**not compiled or tested on Windows/Xbox here**): thin `app.cpp` host, `d2d_painter.{h,cpp}` (Direct2D 1.1, DirectWrite 3 bundled `Inter`, `brand_mark` vectors), `input.{h,cpp}`, async `ports.{h,cpp}`, `Package.appxmanifest.in`, `CMakeLists.txt` |

### Live proof and speed figures on macOS

Measured on this x86_64 Mac with `apps/xbox/preview/mac_host` (`-O2`, linked to `libbridge_c.a` and
`libcurl`) across three consecutive runs of `./apps/xbox/preview/run_demo_journey.sh ... --bench`
against a live isolated demo server, fresh PostgreSQL database, and local artwork server (15 stops:
first start, sign in via remote keyboard, profile chooser, Home, down two rows, title, episodes,
back to exact same focused tile, search, settings, play, pause, back from player, server offline,
server returns):

| Metric | Median (3 runs) | Range | Notes |
|---|---|---|---|
| Cold start to first Home frame | 1,916 ms | 1,827 – 1,916 ms | Includes startup, remote-keyboard sign-in, profile gate, and PNG writes for stops 01–03 |
| Profile OK to first Home frame | 68 ms | 67 – 73 ms | Live core + HTTP `/v1/profiles/{id}/enter`, `/v1/nav`, `/v1/screens/home`, `/v1/titles/...`, `/v1/notifications/count` |
| Focus move (`App::press` + `App::render`, 200 cycles on live Home) | 4.7 us/move | 4.4 – 5.5 us/move | **0 heap allocations** across all 200 cycles in every run |
| Resident memory (RSS) after full 15-stop journey | 77.75 MiB | 77.30 – 81.38 MiB | After 43 live HTTP calls and 44/45 decoded images cached in RAM (~7.6% of Xbox's 1 GB foreground ceiling) |

These figures prove the plain C++20 app controller, protobuf wire bridge, native Rust core, scene
builder, and HTTP/image pipeline on macOS. Only a Windows 10/11 machine with Visual Studio 2022 and
an Xbox console in Developer Mode can prove MSVC/UWP compilation and linking against `bridge_c.lib`,
UWP app-container import certification, Direct2D/DirectWrite/WIC/DXGI presentation, `MediaPlayer`
frame-server video playback, hardware gamepad/remote polling, `PasswordVault` storage, and console
GPU memory behaviour under the 1 GB foreground cap.

The empty two are listed and absent on purpose: a folder here would claim work nothing has released.
`platform/tools/check_rings.py` has no `xbox` family, so nothing yet holds this folder to its ports;
adding one belongs to `platform/tools`.

### Why there are no screens, and what that does not mean any more

**This section said something different until 2026-11-13, and it was wrong by then.** It said the
next thing standing between this folder and a screen was a missing `cpp.rs` in the contract
generator. `cpp.rs` is in `platform/contract/gen/src/` and
`platform/contract/generated/types/Contract.hpp` is on disk: plain aggregates with a reader, a
writer and a JSON parser beside them. `surfaces/remote/reading.cpp` reads it, and
`surfaces/remote/reading_test.cpp` holds that reading against the contract's own fixtures.

That also settles something the Android family paid for and this one never will. There, one Kotlin
file flattens the contract because Java source could not call 184 name-mangled getters (note 210);
that gate closed on the Android side on 2026-11-13. C++ calls them all and always could, so this
surface has no seam and needs none.

What is left before a screen is the drawing, and that needs a Windows machine: every Win2D call, the
swap chain, the font, the picture decode. Note 223 settles the shape of it and names every API. What
a screen *decides* before it draws does not need Windows and is written:
`surfaces/remote/reading.h` is what the contract says is on a page, and `place.h`, `title.h` and
`gate.h` are where the remote is on one: a page of rows, a title's summary with its episodes and
its grid of titles like it, and the profile gate with the panel in front of a locked profile. Note
187's rule is that navigation is designed per screen and not inherited, so each of the three
carries its own key map, its own answer for Left at an edge, its own Back, and its own rule about
what is remembered on the way back.

The input grammar does not wait on that, which is why it exists: a key press never crosses the C
boundary. `EventBody` in `platform/contract/src/core_msg.rs:279` has sixteen kinds and not one of
them is a key - the surface keeps its own focus and sends `Action` and `Address` events, exactly as
`Television.kt:92` and `Browse.kt:109-148` do. A remote surface's key map is therefore entirely the
surface's own, and entirely testable without a core.

### What the door's twins disagree about

Four screens were read against each other to write `door.h` and `keys.h`: `door/Door.kt` and
`door/Door.swift`, `door/SignIn.kt` and `door/SignIn.swift`, the keyboard in `parts/Keyboard.kt`,
`parts/Keyboard.swift` and `parts/Keys.java`, and -- because it turned out to matter -- the
browser's own door at `apps/web/src/surfaces/door.rs`. Where they disagree there is something to
find, and five things were found. None of them is fixed here: this folder may write only inside
`apps/xbox/`.

1. **`Keyboard.swift:88` force-unwraps the key under the remote**, and at the ragged stop there is
   no key there. `rows[row].first { ... }!` is a fatal error on the exact stop the Kotlin's own
   `KeyboardReachTest` reaches in eleven presses. The Kotlin and the Java were both fixed on
   2026-11-13 with a fall back to the last key of the row; the Swift was not. **This one ships**,
   to every tvOS viewer, on all four screens that draw a keyboard, and the shortest path to it ends
   in a viewer typing a password.
2. **`Keyboard.swift` disagrees with itself.** Its `hereIs` -- what a person who cannot see the
   screen is told -- reads the same row through `rows[safe: row]` and a `guard`, and answers an
   empty string rather than crashing. So the spoken answer is safe and the pressed one is not, in
   one file, eight lines apart.
3. **All three twins draw nothing lit at that stop.** `Keyboard.kt:118`, `Keyboard.swift:139` and
   `KeysView.java:107` each decide which key to light by asking `holds(column)` of every key and
   lighting the one that answers -- a second predicate, not the one `press` uses. At the four stops
   that stand on an empty column, nothing answers, so no key is lit while OK types the row's last
   one. The fix of 2026-11-13 stopped the crash and left a stop where the viewer cannot see where
   they are. `keys.h` has one home for the question and `keys_test.cpp` asserts the two readers
   agree at all 360 stops.
4. **Neither television door reads `Features.accounts_required`.** The browser's door does
   (`apps/web/src/surfaces/door.rs:70-76`) and draws a way straight in beside Get Started when the
   server asks for no accounts; the core routes a visitor through on the same flag
   (`platform/core/src/routes.rs:290`). Both television surfaces load `/v1/public/trending`
   whatever the server says and send every OK on the landing to sign in. So on a server that wants
   no accounts, a visitor with a browser is let in and a visitor with a television is sent to make
   an account the server did not ask for. `door.h` takes the browser's shape and nothing more than
   its shape: one stop, after Get Started, opening the home page, and the flag is **given** to the
   landing rather than read in it.
5. **Erase is three different units.** `Keyboard.kt:150` drops one UTF-16 unit, `Keys.java:243`
   drops one code point, `Keyboard.swift:103` drops one grapheme. No letter on the three pages
   today tells the three apart; a page with one astral letter on it would, and the Kotlin would
   leave half of one in the field. This port drops a code point, which is the Java's.

Two smaller things, recorded because they were looked at and are not what they seem:

* `Door.swift:38` says the next card "shows at 1636" and `Door.kt:131` says 1653 for the same two
  numbers. `pageEdge` is 72 and the step is 1581, so 1653 is right and the Swift comment is stale.
  A comment, not behaviour.
* `Door.kt` and `Door.swift` work out the lockup's handover from different values -- the Kotlin
  from the state after the press, the Swift partly from one read before it -- and reach the same
  answer every time, because the one case that would differ is unreachable. `door.cpp` takes the
  Kotlin's, which is the one that does not depend on a value read before the press.

## What is still open

1. ~~**Which native route Xbox takes.**~~ **Answered on 2026-11-12, and the answer is forced.** The
   unverified half of this item is now verified from Microsoft's own pages, and it removes a route
   rather than adding one:

   * **Win32 with the Game Development Kit is not available to us.** Not a blog claim any more: the
     public GDK carries the common parts only, and console work needs the Xbox Extensions, "only
     available under confidential license within an NDA Xbox program". Microsoft's own access page
     requires an organisation onboarded as an Xbox development partner with a GDK Agreement, and
     states that personal Microsoft accounts are no longer supported for that access. One person
     with a console cannot take this route at any price. The GDK itself is in good health - the
     October 2026 release is current - which makes this a licence wall, not a dead end.
   * **UWP with C++/WinRT is the one route left.** It is supported and frozen: "Although still
     supported, UWP is not under active development." Its Xbox doc set is archived. It still
     publishes apps to Xbox, and apps, unlike games, are still accepted. Building on a frozen
     platform is a real cost and it is the only door that opens.
   * **Leaving Xbox out** is no longer the third candidate it was, because a developer account now
     costs nothing and Developer Mode runs on a retail console.

   Decision: **UWP, C++/WinRT, x64, Developer Mode on a retail console.** Rejected: Win32 + GDK, for
   the licence wall above; WebView2, by the owner's rule of 2026-11-11 and because its availability
   on Xbox is still unverified; waiting, because the two pieces that need no console are now built.
   This decision is the lead's to confirm - it is recorded here as the only route the evidence
   leaves standing, not as permission to spend money.
2. **Where the remote surface lives.** Surfaces split by input grammar (owner, 2026-11-11), and
   there are already two remote surfaces: `apps/android/surfaces/tv` and
   `apps/apple/Sources/SurfacesTV`. A third, `apps/tv/page/surfaces`, was deleted on 2026-11-12.
   Xbox would be the third copy of one grammar. Unblocked by
   the owner saying whether a remote surface is one code base or one per family.
3. **Which `DeviceClass` an Xbox reports**, `box` or `tv`. It changes the per class floors the core
   picks (`platform/core/src/config.rs:81`). `host/smoke_test.cpp` uses `box` so the test has a
   value; it is not a decision.
4. **The safe margin.** Netflix keeps 68 px of 1920, which is 3.5%. Microsoft says keep essential
   UI 48 effective pixels from the left and right and 27 from the top and bottom. Those two are in
   different units, and converting between them needs item 1 answered: at XAML's 200% scale
   Microsoft's 48 and 27 are 96 px and 54 px at 1920, and Netflix's 68 px is 34 effective pixels, so
   following the measurement would put our row titles inside the area Microsoft calls unsafe. On
   Win32 with the GDK there is no such scale and the comparison has to be made again. Unblocked by
   item 1, then by the owner choosing, or by one look at a real television.
5. **Gamepad against remote in the contract.** `InputKind` names both
   (`platform/contract/src/client.rs:42`) and the owner's rule sends both to the remote surface.
   Whether the contract should also carry which surface was chosen is for the contract's owner.
6. **How long a held direction waits, and how fast it then repeats.** `Repeat::Hold` is 500 ms and
   `Repeat::Gap` is 120 ms in `surfaces/remote/remote.h`, and both are choices, not measurements.
   Nothing in this tree measures them and Microsoft documents no figure, because on a television
   remote the system owns the repeat and on a gamepad nobody does. Unblocked by one measurement
   against the reference on a television, or by a console. Until then the numbers are wrong by an
   unknown amount and a viewer crossing a long row will feel it.

   **And a second half of it, found while writing the door: which words may repeat at all.**
   `Pad::frame` already makes OK and BACK press edges, so a held A cannot open a title twice. The
   four directions are not press edges, and on the sign in screen Left on the first of the two
   pills is a way *out* of the screen (`SignIn.kt:185`, and the same rule at `PinPanel.kt:99`). A
   held Left therefore answers "go back" once every 120 ms, and a shell that pops a screen per
   answer would walk the viewer out of several. Every other edge on the door and the keyboard is
   idempotent and `door_test.cpp` presses one of them twenty times to say so; this one is not.
   Not fixed in the screen: a rule about which words may repeat belongs in `remote.h` beside the
   clock that repeats them, and putting it in a screen would be a second home for it. Unblocked by
   the owner or the lead saying whether a direction that leaves a screen should be a press edge.
7. **Whether `std`'s four Windows imports are reachable inside an app container.** The library names
   `ucrt`, `api-ms-win-core-synch-l1-2-0`, `bcryptprimitives` and `kernel32`. Unblocked by the
   archived API Sets list for UWP apps read against those four, which can be done from here, and
   settled for certain by one link on a Windows machine. This is the cheapest open item left and the
   next one worth doing.
8. ~~**A C++ emitter in `platform/contract/gen`.**~~ **Answered on 2026-11-13**, and it was already
   answered when this item was last written. `platform/contract/gen/src/cpp.rs` is in the generator
   and `platform/contract/generated/types/Contract.hpp` is on disk; `surfaces/remote/reading.cpp`
   reads it and `surfaces/remote/reading_test.cpp` holds that reading against the contract's own
   fixtures. Nothing was hand-written.
9. **Which Back a television app should answer, and whether it should offer a way out at all.** Three
   screens disagree today. `profiles/Profiles.kt:146` answers Back at the start of a run and does
   nothing, so the Android app stays open; `Profiles.swift:103` answers `false`, which hands the
   press to tvOS, which leaves the app; note 187's own table says the first profile chooser leaves.
   Note 239 section 4 then pressed Back five times on our own television's Home and the app never
   exited, so the table is not what the build does either. Netflix never leaves on Back and offers
   an Exit line in the profile menu instead. `surfaces/remote/gate.h` follows the Kotlin and stays,
   because on Xbox there is no system behaviour to fall back on -- when an app answers neither
   `KeyDown` nor `KeyUp` for B, `SystemNavigationManager::BackRequested` fires and the app must
   implement it. Unblocked by the owner deciding, and note 187 wants a dated correction either way.
10. **The screens with no key map yet.** Every television screen (`place.h`, `title.h`, `gate.h`,
   `help.h`, `settings.h`, `notifications.h`, `search.h`, `door.h`, `watch.h`) and shared input part
   (`keys.h`, `search.h::LetterKeys`) now has its C++ key map and unit suite tested without Windows;
   what stays unbuilt on Xbox is the Direct2D/Win2D UWP drawing shell and WinRT ports/adapters
   once a Windows toolchain is available.
11. ~~**Whether a trending card should open its title on a server that asks for no accounts.**~~
   **Answered on 2026-12-26 (`96fbcb2a`)**: when `accounts_required == false`, the core holds
   `Target::Wait` while `/v1/hello` is in flight and routes `/` directly to `Target::Home`, skipping
   the Welcome/Door journey altogether. The Door landing opens only when `accounts_required == true`
   and carries no guest `Home` / `LookRound` stop.
12. **A notice from the server against the step it belongs to.** `cardsOf(arrived, season)` on the
   two television title pages is the shape for an answer that may arrive for a state the page has
   since left. Nothing in `door.h` needs it: the one answer the landing waits for,
   `/v1/public/trending`, is keyed on no state, and `Landing::arrived` takes the titles directly.
   The place the shape would apply on this screen is the sign in notice --
   a refusal that lands after the viewer has cancelled back to the email step is drawn under the
   wrong field in both twins -- and the notice is the shell's and the core's, above this file.
13. **What a screen reader is handed, on any of these screens.** `Place.java` has `says` and this
   port has nothing, because there is no automation provider to hand a sentence to without XAML
   (note 223 open item 7). Both new files answer *what* the remote is on and neither says a word;
   the word belongs above them. Unblocked by the drawing, which is a Windows machine.

## Screen rules audit against Microsoft's Designing-for-TV guidance

`apps/xbox/scene/screen_rules_test.cpp` (run by `./apps/xbox/check.sh`) audits all 20 rendered
screen states against Microsoft's Designing-for-TV rules at 1920x1080 (`200%` scale):
- **Safe area (`paint::Safe`):** 96 px left/right (48 epx), 54 px top/bottom (27 epx)
- **Minimum interactive control:** 64 px (32 epx)
- **Minimum reading text:** 30 px (15 epx)
- **Minimum small text:** 24 px (12 epx)

Where our matched TV family (`apps/android/surfaces/tv`, `apps/apple/Sources/SurfacesTelevision`,
and Netflix TV measurements) intentionally sits below Microsoft's recommendation, Xbox preserves
family parity without altering those numbers alone and enforces the family floor via
`screen_rules_test.cpp`:

| Rule | Microsoft target (1080p) | TV-family places under target (preserved for parity) |
|---|---|---|
| Safe area (horizontal) | 96 px (`x in 96..1824`) | `PAGE_EDGE = 72 px` on TopBar, Browse rows, Title, Episodes, Search, TrackPanel; `ProfileMenu` drawer card at `x = 50 px`; Help/Settings menu rail at `x = 94 px`; ProfileGate feature title right edge `1856 px` |
| Safe area (vertical) | 54 px (`y in 54..1026`) | TopBar at `y = 36 px` (avatar `44 px`, `Y` hint `49 px`); `ProfileMenu` header card at `y = 26 px`; `TitleSummary` logo box top `y = 26 px` (bottom-aligned title); `ProfileGate` bottom metadata at `bottom = 1028 px` |
| Smallest control | 64 px | TopBar avatar `48x48 px`; Search letter keys `62x62 px`; SignIn keyboard keys `63x63 px` (`Done`/`Cancel` `62 px`); vertical menu rows (`Title`, `Episodes`, `Settings`, `Help`, `Reminder`) `63 px`; SignIn / Search / Watch compact chips & rating pills `54..62 px` |
| Reading body text | 30 px | Fact metadata lines (`Browse`, `DoorLanding`, `Title`, `Episodes`) `24 px`; SignIn & ProfileGate helper lines `26 px`; Title synopsis, Help facts & Watch rating hint `28 px` |
| Small text | 24 px | TopBar 48 px avatar initial (`48 * 0.46 = 22 px`), Title credits (`22 px`), `AgeTicket` maturity pill (`20 px`) |

Licensed under either of MIT or Apache 2.0, at your option.
