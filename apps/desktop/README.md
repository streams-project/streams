# desktop

Native desktop host and runnable Scene-to-SVG binary (`desktop`) for Windows, Linux, and macOS (without replacing `apps/apple`'s native macOS SwiftUI app).

Part of an open video platform. The core is linked as native Rust (`core-rules` + `offline`), not WebAssembly and not through the C bridge. `./check` covers this crate via the root workspace (`cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, and `check_rings.py`).

## Current Capabilities

| Module | What it provides |
|---|---|
| `src/ports.rs` | `Network`, `Secrets`, `Store`, and `Player` (including `Player::listen(DriverReport)` for `EventBody::Driver` feedback) |
| `src/host.rs` | `Host::open`, `Host::with_ports`, `Host::step`, `Host::driver`, `Host::drain`, `Host::wait`, `Settings::from_deployment` |
| `src/adapters/network.rs` | `HttpNetwork` (reqwest over rustls, deadline covers reading the body; `watch()` reachability still open) |
| `src/adapters/secrets.rs` | `FileSecrets` (atomic hex-named files, Unix `0600`; OS keychain handoff below) |
| `src/adapters/store.rs` | `FileStore` (atomic hex-named files for offline queue and cached bodies) |
| `src/adapters/player.rs` | `SubprocessPlayer` (`mpv` Unix socket IPC event listener + `parse_mpv_ipc_line`, `ffplay` fallback, `SelectAudio`/`SelectText` forwarding via `--aid`/`--sid` + IPC, immediate `DriverEvent::Error` on unavailable/failed launch, Windows `PATHEXT` lookup) + `NoPlayer` |
| `src/adapters/downloads.rs` | `FileDownloads` standalone offline download engine (not yet wired into `Host` / `Surface`) |
| `src/games.rs` | `DesktopGamesRunner` (`wasmi` sandboxed built-in games; `streams-gaming-integration` worktree also adds Godot `.pck` adapter) |
| `src/surfaces/` | Toolkit-agnostic `Scene` layout graph: `door`, `sign_in`, `gate`, `browse`, `watch` (Play/Pause, ±10 s seek, Start Over, Retry on failure, skip windows, age card, Still Watching, audio/subtitle track pills, keyboard shortcuts), plus `Activate`, `NotFound`, and `Upgrade` message cards |
| `src/main.rs` | Runnable `desktop` binary: connects `Host::open` + `Surface::new`, supports `--server`, `--data-dir`, `--width`, `--height`, `--route`, `--svg`, and `--interactive` stdin commands (`go`, `key`, `type`, `svg`, `quit`), and renders `Scene` to self-contained SVG resolved against `brand.json` with zero new dependencies |

## Run Locally

```sh
RUSTUP_TOOLCHAIN=stable cargo run --locked -p desktop --bin desktop -- \
  --server http://127.0.0.1:8080 --route /browse --svg /tmp/desktop-browse.svg
```

## Bounded Native Windowing Toolkit & OS Handoff

No external GUI crate was added because root `Cargo.toml` / `Cargo.lock` are shared across concurrent sessions. Unblocking a real GPU-rendered OS window with Arabic/Hebrew shaping requires owner approval of:

1. **Painter & Windowing** (root `Cargo.toml` + `Cargo.lock`): `winit` (window/input loop), `wgpu` or `vello` (GPU compositor for `Scene` plates/images/clips), `cosmic-text` (HarfBuzz + bidi shaping for Arabic/Hebrew across 9 of 18 languages), and `accesskit` + `accesskit_winit` (NSAccessibility / UIA / AT-SPI bridge).
2. **OS Keychain** (`adapters/secrets.rs`): `keyring` (or per-OS `Security.framework`, CredWrite/DPAPI, Secret Service `oo7`) replacing `FileSecrets` plaintext files (especially on Windows where files inherit folder ACLs).
3. **Embedded Media Surface** (`adapters/player.rs`): `libmpv` binding rendered into the native window behind `Watch` overlays, feeding the existing `Player::listen(DriverReport)` channel.
4. **Network Reachability** (`adapters/network.rs`): OS-native `watch()` callback emitting `EventBody::Network { online }` (e.g., NetworkManager/D-Bus on Linux, `NotifyNetworkInterfaceChange` on Windows).
5. **macOS Product Strategy**: Clarify whether macOS ships `apps/apple`'s native SwiftUI/AVFoundation/CoreText app alone, keeping `apps/desktop` focused on Windows and Linux.

Licensed under either of MIT or Apache 2.0, at your option.
