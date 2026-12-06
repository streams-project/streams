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
