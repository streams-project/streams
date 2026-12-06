# Harmony on Windows: handoff for the Claude session on the Windows partition

Written 2026-12-06 on the Mac. Read this first, then `apps/harmony/README.md` and `OPEN-QUESTIONS.md`.

## Why this session exists
HarmonyOS's emulator runs on bare-metal Windows 10 (not in a VM, not on an Intel Mac, per Huawei's
"Working Environment" page, updated 2026-12-01). This Windows partition (Boot Camp on a 2019
MacBook Pro, Radeon Pro 5500M) is the only place the Harmony ArkTS app can be compiled and run.
Nothing in `apps/harmony` has ever been compiled: the `.ets` files, the napi bridge against the
real `napi/native_api.h`, and `CMakeLists.txt` are all unverified.

## Owner's decision (decision 89, 2026-12-06): option C
Harmony stays on the JSON handle for now. Do NOT switch it to protobuf in this session. First
get it to build and run on the emulator on JSON. The protobuf work (D6d, D6e, in
`.tmp/d6-spec.md` on the Mac, summarised here) comes after, with real compiler feedback:
- the napi bridge already carries protobuf as ArrayBuffers (`open_proto`, `step_proto`, D6b);
- the ports return HTTP bodies as text and must become ArrayBuffers end to end (`ports/Ports.ets`
  and its callers); the core's step messages need a byte-preserving codec because HTTP bodies are
  `bytes` on the protobuf handle.

## What to do, in order
1. Install: DevEco Studio (Windows build), Node, Rust (`rustup`), Git, Python 3. The AMD display
   driver must be 24.1.1 or newer for DevEco 6.0 and later; whether it installs on this Radeon
   under Boot Camp is unknown. Record the result.
2. Branch: `git switch tasks/boundaries && git switch -c tasks/harmony-windows`.
3. Build the core for OpenHarmony: `apps/harmony/build-core.sh` (a `sh` script: run it from Git
   Bash). It needs the OHOS NDK/Rust targets (`aarch64-unknown-linux-ohos`,
   `x86_64-unknown-linux-ohos`) from the DevEco SDK; whether `OHOS_ARCH` is the variable the SDK's
   toolchain sets is OPEN QUESTION Q1.
4. Open the project in DevEco, build the HAP, run it on a phone emulator (x86_64 must be named in
   `abiFilters`, see `CMakeLists.txt`). Fix compile errors in the `.ets` files; they have never
   been through the ArkTS linter.
5. Run `apps/harmony/check.sh` where it runs (it needs `cc`; skip the parts that cannot run on
   Windows and say which).

## Rules that apply here too
- Never commit keys. Keys and local settings live in `/.config/` (git-ignored, copied by hand from
  the Mac). Read them from the environment; never print them or write them in notes or commits.
- Commit messages carry no `Co-Authored-By` line and no "Generated with" line. Use the local git
  author.
- Record what you learn in `notes/` (create it if missing): measured numbers with the command
  that measured them, wrong beliefs with their correction, things tried and abandoned with why.
  Mark each claim verified (ran it) or assumed.
- Do not push to `tasks/boundaries` or `main`. Push only `tasks/harmony-windows`. The owner
  returns to the Mac session, which reviews the diff and merges.
- Copy `~/.claude/CLAUDE.md` and `~/.claude/rules/notes-and-findings.md` from the Mac if you want
  the owner's global rules; the points above are the ones that matter here.

## What the Mac session already knows (so you do not repeat it)
- D6a: `Core::openProto` for Xbox. D6b: the napi `open_proto` and `step_proto`.
  D6c: the Xbox protobuf reader. All pass on the Mac.
- OpenHarmony's `napi_create_arraybuffer` and `napi_get_arraybuffer_info` are ASSUMED to match the
  upstream Node-API declarations; the real header is the first thing to check.
- Cloud devices are reportedly unavailable to accounts outside China (unverified).
