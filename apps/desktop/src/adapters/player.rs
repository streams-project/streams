//! Desktop playback adapter: spawns `mpv` or `ffplay` for media playback, or falls back
//! cleanly to `NoPlayer` when no player binary is available.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use contract::driver::{DriverCommand, DriverEvent, ErrorClass, Track};
use tokio::runtime::Handle;

use crate::ports::{DriverReport, Player};

/// Environment override pointing to an explicit `mpv`, `ffplay`, or mock player binary.
pub const PLAYER_BIN_ENV: &str = "STREAMS_DESKTOP_PLAYER_BIN";

/// Empty-state fallback preserved for callers and tests that explicitly request a silent sink.
pub struct NoPlayer;

impl Player for NoPlayer {
    fn command(&mut self, _given: DriverCommand) {}
}

/// Supported external player process backends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerBackend {
    Mpv,
    Ffplay,
    Custom,
}

impl PlayerBackend {
    #[must_use]
    pub fn from_binary_path(path: &Path) -> Self {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if name.contains("mpv") {
            Self::Mpv
        } else if name.contains("ffplay") {
            Self::Ffplay
        } else {
            Self::Custom
        }
    }
}

#[derive(Clone, Debug)]
struct ActiveSource {
    generation: u32,
    url: String,
    max_height: Option<u32>,
    max_bitrate: Option<u32>,
    headers: BTreeMap<String, String>,
    position_ms: u64,
    paused: bool,
    rate_percent: u32,
    audio_track: Option<String>,
    text_track: Option<String>,
    started_at: Option<Instant>,
}

/// Sentinel meaning the current `ffplay` process has not reported a media clock yet.
const NO_REPORTED_POSITION: u64 = u64::MAX;

/// Subprocess-backed desktop [`Player`] supporting `mpv`, `ffplay`, and `STREAMS_DESKTOP_PLAYER_BIN`.
///
/// Falls back cleanly with a user-facing diagnostic message when neither binary is present.
pub struct SubprocessPlayer {
    backend: Option<(PlayerBackend, PathBuf)>,
    active: Option<ActiveSource>,
    volume_percent: u32,
    child: Option<Arc<Mutex<Option<Child>>>>,
    /// Raised while a playlist is still being read for the `ffplay` that will open one part of it.
    choosing: Arc<AtomicBool>,
    /// The playlist last read, and the one stream chosen out of it.
    chosen: Arc<Mutex<Option<(String, String)>>>,
    ipc_socket: Option<PathBuf>,
    ipc_stop: Option<Arc<AtomicBool>>,
    first_frame_seen: Arc<AtomicBool>,
    pause_on_first_frame: Arc<AtomicBool>,
    /// Last live media clock reported by the current `ffplay` child (`NO_REPORTED_POSITION` until one arrives).
    reported_position_ms: Arc<AtomicU64>,
    runtime: Option<Handle>,
    report: Option<Arc<dyn Fn(u32, DriverEvent) + Send + Sync + 'static>>,
    last_launch_args: Option<Vec<String>>,
    last_error: Option<String>,
    use_ipc: bool,
}

impl Default for SubprocessPlayer {
    fn default() -> Self {
        Self::detect()
    }
}

impl Drop for SubprocessPlayer {
    fn drop(&mut self) {
        self.stop_child();
    }
}

impl SubprocessPlayer {
    /// Detect `STREAMS_DESKTOP_PLAYER_BIN`, then `mpv`, then `ffplay` in `PATH`.
    #[must_use]
    pub fn detect() -> Self {
        let env_bin = std::env::var(PLAYER_BIN_ENV)
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        Self::detect_with(env_bin.as_deref(), std::env::var_os("PATH").as_deref())
    }

    /// The same player, able to read a playlist before `ffplay` opens it.
    #[must_use]
    pub fn on(mut self, runtime: Handle) -> Self {
        self.runtime = Some(runtime);
        self
    }

    /// Construct a player from an explicit binary path and backend flavor.
    #[must_use]
    pub fn with_binary(backend: PlayerBackend, program: impl Into<PathBuf>) -> Self {
        Self {
            backend: Some((backend, program.into())),
            active: None,
            volume_percent: 100,
            child: None,
            choosing: Arc::new(AtomicBool::new(false)),
            chosen: Arc::new(Mutex::new(None)),
            ipc_socket: None,
            ipc_stop: None,
            first_frame_seen: Arc::new(AtomicBool::new(false)),
            pause_on_first_frame: Arc::new(AtomicBool::new(false)),
            reported_position_ms: Arc::new(AtomicU64::new(NO_REPORTED_POSITION)),
            runtime: None,
            report: None,
            last_launch_args: None,
            last_error: None,
            use_ipc: backend == PlayerBackend::Mpv,
        }
    }

    /// Deterministic detection helper accepting an optional override and `PATH`.
    #[must_use]
    pub fn detect_with(env_override: Option<&str>, path_env: Option<&std::ffi::OsStr>) -> Self {
        if let Some(raw) = env_override {
            let candidate = PathBuf::from(raw);
            if let Some(resolved) = resolve_executable(&candidate, path_env) {
                let kind = PlayerBackend::from_binary_path(&resolved);
                return Self::with_binary(kind, resolved);
            }
            return Self::unavailable(format!(
                "Configured desktop player binary `{raw}` ({PLAYER_BIN_ENV}) was not found or is not executable."
            ));
        }

        for (kind, name) in [
            (PlayerBackend::Mpv, "mpv"),
            (PlayerBackend::Ffplay, "ffplay"),
        ] {
            if let Some(resolved) = resolve_executable(Path::new(name), path_env) {
                return Self::with_binary(kind, resolved);
            }
        }

        Self::unavailable(format!(
            "No desktop video player installed (checked mpv and ffplay in PATH; set {PLAYER_BIN_ENV} to override)."
        ))
    }

    fn unavailable(reason: String) -> Self {
        Self {
            backend: None,
            active: None,
            volume_percent: 100,
            child: None,
            choosing: Arc::new(AtomicBool::new(false)),
            chosen: Arc::new(Mutex::new(None)),
            ipc_socket: None,
            ipc_stop: None,
            first_frame_seen: Arc::new(AtomicBool::new(false)),
            pause_on_first_frame: Arc::new(AtomicBool::new(false)),
            reported_position_ms: Arc::new(AtomicU64::new(NO_REPORTED_POSITION)),
            runtime: None,
            report: None,
            last_launch_args: None,
            last_error: Some(reason),
            use_ipc: false,
        }
    }

    fn emit(&self, generation: u32, event: DriverEvent) {
        if let Some(report) = &self.report {
            report(generation, event);
        }
    }

    /// Active backend kind, or `None` when falling back to `NoPlayer`.
    #[must_use]
    pub fn backend(&self) -> Option<PlayerBackend> {
        self.backend.as_ref().map(|(kind, _)| *kind)
    }

    /// Path to the selected player executable, if detected.
    #[must_use]
    pub fn program(&self) -> Option<&Path> {
        self.backend.as_ref().map(|(_, path)| path.as_path())
    }

    /// User-facing reason playback is unavailable or last launch failed.
    #[must_use]
    pub fn unavailable_reason(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Exact argument list passed to the most recent spawned player process.
    #[must_use]
    pub fn last_launch_args(&self) -> Option<&[String]> {
        self.last_launch_args.as_deref()
    }

    /// True if a child player process is currently alive.
    pub fn is_running(&mut self) -> bool {
        let Some(slot) = self.child.as_ref() else {
            return false;
        };
        let mut guard = slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(child) = guard.as_mut() else {
            if self.choosing.load(Ordering::Relaxed) {
                return true;
            }
            drop(guard);
            self.child = None;
            return false;
        };
        match child.try_wait() {
            Ok(None) => true,
            Ok(Some(_)) | Err(_) => {
                *guard = None;
                drop(guard);
                self.child = None;
                false
            }
        }
    }

    /// Terminate any running player subprocess and clean up temporary IPC socket files.
    pub fn stop(&mut self) {
        self.stop_child();
        self.active = None;
    }

    /// Build CLI arguments for the configured backend without spawning a process.
    #[must_use]
    pub fn build_args(
        backend: PlayerBackend,
        url: &str,
        headers: &BTreeMap<String, String>,
        start_at_ms: u64,
        volume_percent: u32,
        ipc_socket: Option<&Path>,
    ) -> Vec<String> {
        Self::build_args_with_rate(
            backend,
            url,
            headers,
            start_at_ms,
            volume_percent,
            100,
            ipc_socket,
        )
    }

    /// Build CLI arguments including an explicit playback rate percentage (`100` = `1.0x`).
    #[must_use]
    pub fn build_args_with_rate(
        backend: PlayerBackend,
        url: &str,
        headers: &BTreeMap<String, String>,
        start_at_ms: u64,
        volume_percent: u32,
        rate_percent: u32,
        ipc_socket: Option<&Path>,
    ) -> Vec<String> {
        match backend {
            PlayerBackend::Mpv => build_mpv_args(
                url,
                headers,
                start_at_ms,
                volume_percent,
                rate_percent,
                ipc_socket,
            ),
            PlayerBackend::Ffplay => {
                build_ffplay_args(url, headers, start_at_ms, volume_percent, rate_percent)
            }
            PlayerBackend::Custom => {
                build_custom_args(url, headers, start_at_ms, volume_percent, rate_percent)
            }
        }
    }

    fn stop_child(&mut self) {
        self.pause_on_first_frame.store(false, Ordering::Relaxed);
        self.first_frame_seen.store(false, Ordering::Relaxed);
        self.reported_position_ms = Arc::new(AtomicU64::new(NO_REPORTED_POSITION));
        if let Some(stop) = self.ipc_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        if let Some(slot) = self.child.take() {
            let mut held = slot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            // Under the same lock the reader of a playlist looks at it, so nothing starts after this.
            self.choosing.store(false, Ordering::Relaxed);
            if let Some(mut child) = held.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        if let Some(sock) = self.ipc_socket.take() {
            let _ = std::fs::remove_file(sock);
        }
    }

    fn spawn_active(&mut self) {
        self.stop_child();
        let Some((kind, program)) = self.backend.clone() else {
            return;
        };
        let Some(active) = self.active.as_ref() else {
            return;
        };
        let generation = active.generation;
        if !is_safe_media_target(&active.url) {
            self.last_error = Some("Refused unsafe media target".to_owned());
            self.emit(
                generation,
                DriverEvent::Error {
                    class: ErrorClass::Network,
                },
            );
            return;
        }

        if kind == PlayerBackend::Ffplay
            && is_http_hls_url(&active.url)
            && let (Some(runtime), Some(report)) = (self.runtime.clone(), self.report.clone())
        {
            self.spawn_chosen(program, runtime, report);
            return;
        }

        let ipc_socket = if self.use_ipc && kind == PlayerBackend::Mpv {
            #[cfg(unix)]
            {
                Some(next_ipc_socket_path())
            }
            #[cfg(not(unix))]
            {
                None
            }
        } else {
            None
        };

        let mut args = Self::build_args_with_rate(
            kind,
            &active.url,
            &active.headers,
            active.position_ms,
            self.volume_percent,
            active.rate_percent,
            ipc_socket.as_deref(),
        );
        if kind == PlayerBackend::Mpv {
            if let Some(audio) = &active.audio_track {
                args.insert(0, format!("--aid={audio}"));
            }
            match &active.text_track {
                Some(text) => args.insert(0, format!("--sid={text}")),
                None => args.insert(0, String::from("--sid=no")),
            }
        }
        self.last_launch_args = Some(args.clone());

        let mut cmd = Command::new(&program);
        let pipe_ffplay_stderr = kind == PlayerBackend::Ffplay && self.report.is_some();
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(if pipe_ffplay_stderr {
                Stdio::piped()
            } else {
                Stdio::null()
            });

        match cmd.spawn() {
            Ok(mut child) => {
                let ffplay_stderr = if pipe_ffplay_stderr {
                    child.stderr.take()
                } else {
                    None
                };
                let child_slot = Arc::new(Mutex::new(Some(child)));
                self.child = Some(Arc::clone(&child_slot));
                let first_frame_seen = Arc::new(AtomicBool::new(false));
                let pause_on_first_frame = Arc::new(AtomicBool::new(false));
                let reported_position_ms = Arc::new(AtomicU64::new(NO_REPORTED_POSITION));
                self.first_frame_seen = Arc::clone(&first_frame_seen);
                self.pause_on_first_frame = Arc::clone(&pause_on_first_frame);
                self.reported_position_ms = Arc::clone(&reported_position_ms);
                if let Some(active) = self.active.as_mut() {
                    active.started_at = Some(Instant::now());
                    active.paused = false;
                }
                if let Some(sock) = ipc_socket.clone()
                    && let Some(report) = self.report.clone()
                {
                    let stop = Arc::new(AtomicBool::new(false));
                    spawn_mpv_ipc_listener(sock, generation, report, Arc::clone(&stop));
                    self.ipc_stop = Some(stop);
                } else if let Some(stderr) = ffplay_stderr
                    && let Some(report) = self.report.clone()
                {
                    let stop = Arc::new(AtomicBool::new(false));
                    spawn_ffplay_stderr_listener(
                        stderr,
                        generation,
                        report,
                        Arc::clone(&stop),
                        ChildSigns {
                            first_frame_seen,
                            pause_on_first_frame,
                            reported_position_ms,
                        },
                        child_slot,
                    );
                    self.ipc_stop = Some(stop);
                }
                self.ipc_socket = ipc_socket;
                self.last_error = None;
            }
            Err(err) => {
                if let Some(sock) = ipc_socket {
                    let _ = std::fs::remove_file(sock);
                }
                self.last_error = Some(format!("Could not launch `{}`: {err}", program.display()));
                self.emit(
                    generation,
                    DriverEvent::Error {
                        class: ErrorClass::Unknown,
                    },
                );
            }
        }
    }

    /// Start `ffplay` on one stream of a playlist. Reading the playlist can take two seconds, so it
    /// happens beside the window and not in its way; until then the player counts as running.
    fn spawn_chosen(
        &mut self,
        program: PathBuf,
        runtime: Handle,
        report: Arc<dyn Fn(u32, DriverEvent) + Send + Sync + 'static>,
    ) {
        let Some(active) = self.active.as_mut() else {
            return;
        };
        active.started_at = Some(Instant::now());
        active.paused = false;
        let active = active.clone();
        let volume_percent = self.volume_percent;
        let slot = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        self.child = Some(Arc::clone(&slot));
        self.ipc_stop = Some(Arc::clone(&stop));
        self.choosing = Arc::new(AtomicBool::new(true));
        self.first_frame_seen = Arc::new(AtomicBool::new(false));
        self.pause_on_first_frame = Arc::new(AtomicBool::new(false));
        self.reported_position_ms = Arc::new(AtomicU64::new(NO_REPORTED_POSITION));
        self.last_error = None;
        let choosing = Arc::clone(&self.choosing);
        let chosen = Arc::clone(&self.chosen);
        let first_frame_seen = Arc::clone(&self.first_frame_seen);
        let pause_on_first_frame = Arc::clone(&self.pause_on_first_frame);
        let reported_position_ms = Arc::clone(&self.reported_position_ms);

        std::thread::spawn(move || {
            let known = chosen
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone()
                .filter(|(from, _)| *from == active.url);
            let url = if let Some((_, url)) = known {
                url
            } else {
                let url = resolve_ffplay_hls_variant(
                    &runtime,
                    &active.url,
                    &active.headers,
                    active.max_height,
                    active.max_bitrate,
                )
                .unwrap_or_else(|| active.url.clone());
                *chosen
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) =
                    Some((active.url.clone(), url.clone()));
                url
            };
            let args = Self::build_args_with_rate(
                PlayerBackend::Ffplay,
                &url,
                &active.headers,
                active.position_ms,
                volume_percent,
                active.rate_percent,
                None,
            );
            let mut held = slot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !choosing.swap(false, Ordering::Relaxed) {
                return;
            }
            match Command::new(&program)
                .args(&args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(mut child) => {
                    let stderr = child.stderr.take();
                    *held = Some(child);
                    drop(held);
                    if let Some(stderr) = stderr {
                        spawn_ffplay_stderr_listener(
                            stderr,
                            active.generation,
                            report,
                            stop,
                            ChildSigns {
                                first_frame_seen,
                                pause_on_first_frame,
                                reported_position_ms,
                            },
                            slot,
                        );
                    }
                }
                Err(err) => {
                    drop(held);
                    eprintln!(
                        "warn desktop.player could not launch `{}`: {err}",
                        program.display()
                    );
                    report(
                        active.generation,
                        DriverEvent::Error {
                            class: ErrorClass::Unknown,
                        },
                    );
                }
            }
        });
    }

    fn is_ffplay(&self) -> bool {
        self.backend
            .as_ref()
            .is_some_and(|(kind, _)| *kind == PlayerBackend::Ffplay)
    }

    fn sync_reported_position(&mut self) -> bool {
        let reported = self.reported_position_ms.load(Ordering::Acquire);
        if reported == NO_REPORTED_POSITION {
            return false;
        }
        if let Some(active) = self.active.as_mut() {
            active.position_ms = reported;
        }
        true
    }

    fn snapshot_elapsed_ms(&mut self) {
        if self.sync_reported_position() {
            if let Some(active) = self.active.as_mut() {
                active.started_at = None;
            }
            return;
        }
        // Before ffplay emits a media clock, keep the requested start so playlist lookup,
        // probing or buffering never advances the resume offset.
        if self.is_ffplay() {
            if let Some(active) = self.active.as_mut() {
                active.started_at = None;
            }
            return;
        }
        if let Some(active) = self.active.as_mut()
            && !active.paused
            && let Some(started) = active.started_at.take()
        {
            let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
            let scaled = elapsed.saturating_mul(u64::from(active.rate_percent)) / 100;
            active.position_ms = active.position_ms.saturating_add(scaled);
        }
    }

    #[cfg(unix)]
    fn try_mpv_ipc(ipc_socket: Option<&Path>, payload: &str) -> bool {
        use std::io::Write as _;
        use std::os::unix::net::UnixStream;

        let Some(sock) = ipc_socket else {
            return false;
        };
        let Ok(mut stream) = UnixStream::connect(sock) else {
            return false;
        };
        stream.write_all(payload.as_bytes()).is_ok()
    }

    #[cfg(not(unix))]
    fn try_mpv_ipc(_ipc_socket: Option<&Path>, _payload: &str) -> bool {
        false
    }
}

impl Player for SubprocessPlayer {
    fn listen(&mut self, report: DriverReport) {
        self.report = Some(Arc::from(report));
    }

    fn command(&mut self, given: DriverCommand) {
        match given {
            DriverCommand::Open {
                url,
                headers,
                start_at_ms,
                generation,
                max_height,
                max_bitrate,
                ..
            } => {
                self.active = Some(ActiveSource {
                    generation,
                    url,
                    max_height,
                    max_bitrate,
                    headers,
                    position_ms: start_at_ms,
                    paused: false,
                    rate_percent: 100,
                    audio_track: None,
                    text_track: None,
                    started_at: None,
                });
                if self.backend.is_some() {
                    self.spawn_active();
                } else {
                    eprintln!(
                        "warn desktop.player {}",
                        self.last_error
                            .as_deref()
                            .unwrap_or("no player backend installed")
                    );
                    self.emit(
                        generation,
                        DriverEvent::Error {
                            class: ErrorClass::Unknown,
                        },
                    );
                }
            }
            DriverCommand::Play => {
                self.pause_on_first_frame.store(false, Ordering::Relaxed);
                let is_paused = self.active.as_ref().is_some_and(|a| a.paused);
                let running = self.is_running();
                if is_paused
                    && running
                    && (!self.first_frame_seen.load(Ordering::Relaxed)
                        || Self::try_mpv_ipc(
                            self.ipc_socket.as_deref(),
                            "{\"command\":[\"set_property\",\"pause\",false]}\n",
                        ))
                {
                    if let Some(active) = self.active.as_mut() {
                        active.paused = false;
                        active.started_at = Some(Instant::now());
                    }
                    return;
                }
                if self.active.is_some() && (is_paused || !running) {
                    self.sync_reported_position();
                    if let Some(active) = self.active.as_mut() {
                        active.paused = false;
                    }
                    self.spawn_active();
                }
            }
            DriverCommand::Pause => {
                let running = self.is_running();
                if self.active.is_some() {
                    self.snapshot_elapsed_ms();
                    if running
                        && Self::try_mpv_ipc(
                            self.ipc_socket.as_deref(),
                            "{\"command\":[\"set_property\",\"pause\",true]}\n",
                        )
                    {
                        if let Some(active) = self.active.as_mut() {
                            active.paused = true;
                        }
                        return;
                    }
                    // If `ffplay` has not reached FirstFrame yet, let it emit FirstFrame before
                    // stopping it so Core transitions `Starting -> Paused` and clears its start
                    // deadline instead of timing out with `error.no_source`.
                    if running
                        && self.report.is_some()
                        && self
                            .backend
                            .as_ref()
                            .is_some_and(|(k, _)| *k == PlayerBackend::Ffplay)
                        && !self.first_frame_seen.load(Ordering::Relaxed)
                    {
                        if let Some(active) = self.active.as_mut() {
                            active.paused = true;
                        }
                        self.pause_on_first_frame.store(true, Ordering::Relaxed);
                        return;
                    }
                    if let Some(active) = self.active.as_mut() {
                        active.paused = true;
                    }
                    self.stop_child();
                }
            }
            DriverCommand::Seek { to_ms } => {
                let running = self.is_running();
                self.reported_position_ms = Arc::new(AtomicU64::new(NO_REPORTED_POSITION));
                let ipc_sock = self.ipc_socket.as_deref();
                if let Some(active) = self.active.as_mut() {
                    active.position_ms = to_ms;
                    if running {
                        let secs = format_seconds(to_ms);
                        let cmd = format!("{{\"command\":[\"seek\",{secs},\"absolute\"]}}\n");
                        if Self::try_mpv_ipc(ipc_sock, &cmd) {
                            active.started_at = (!active.paused).then(Instant::now);
                            return;
                        }
                    }
                    let should_respawn = !active.paused;
                    if should_respawn {
                        self.spawn_active();
                    }
                }
            }
            DriverCommand::Volume { percent } => {
                let clamped = percent.min(100);
                if self.volume_percent == clamped {
                    return;
                }
                self.volume_percent = clamped;
                if !self.is_running() {
                    return;
                }
                let cmd = format!("{{\"command\":[\"set_property\",\"volume\",{clamped}]}}\n");
                if Self::try_mpv_ipc(self.ipc_socket.as_deref(), &cmd) {
                    return;
                }
                let paused = self.active.as_ref().is_some_and(|active| active.paused);
                if paused && !self.pause_on_first_frame.load(Ordering::Relaxed) {
                    self.stop_child();
                    return;
                }
                self.snapshot_elapsed_ms();
                self.spawn_active();
                if paused {
                    self.command(DriverCommand::Pause);
                }
            }
            DriverCommand::SelectAudio { track } => {
                let running = self.is_running();
                let ipc_sock = self.ipc_socket.as_deref();
                if let Some(active) = self.active.as_mut() {
                    active.audio_track = Some(track.clone());
                    if running && let Ok(encoded) = serde_json::to_string(&track) {
                        let cmd = format!(r#"{{"command":["set_property","aid",{encoded}]}}"#);
                        let _ = Self::try_mpv_ipc(ipc_sock, &format!("{cmd}\n"));
                    }
                }
            }
            DriverCommand::SelectText { track } => {
                let running = self.is_running();
                let ipc_sock = self.ipc_socket.as_deref();
                if let Some(active) = self.active.as_mut() {
                    active.text_track.clone_from(&track);
                    if running {
                        let value = track.as_deref().map_or_else(
                            || String::from("\"no\""),
                            |id| {
                                serde_json::to_string(id).unwrap_or_else(|_| String::from("\"no\""))
                            },
                        );
                        let cmd = format!(r#"{{"command":["set_property","sid",{value}]}}"#);
                        let _ = Self::try_mpv_ipc(ipc_sock, &format!("{cmd}\n"));
                    }
                }
            }
            DriverCommand::Rate { percent } => {
                let clamped = percent.clamp(25, 400);
                let running = self.is_running();
                if self.active.is_some() {
                    self.snapshot_elapsed_ms();
                }
                let ipc_sock = self.ipc_socket.clone();
                if let Some(active) = self.active.as_mut() {
                    active.rate_percent = clamped;
                    if running {
                        let speed = format_rate(clamped);
                        let cmd = format!("{{\"command\":[\"set_property\",\"speed\",{speed}]}}\n");
                        if Self::try_mpv_ipc(ipc_sock.as_deref(), &cmd) {
                            active.started_at = (!active.paused).then(Instant::now);
                            return;
                        }
                    }
                    let should_respawn = !active.paused && running;
                    if should_respawn {
                        self.spawn_active();
                    }
                }
            }
            DriverCommand::Close => {
                if self.is_running() {
                    let _ =
                        Self::try_mpv_ipc(self.ipc_socket.as_deref(), "{\"command\":[\"quit\"]}\n");
                }
                self.stop();
            }
            _ => {}
        }
    }
}

fn is_safe_media_target(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.contains(['\r', '\n', '\0']) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("://") {
        lower.starts_with("https://")
            || lower.starts_with("http://")
            || lower.starts_with("file://")
    } else {
        true
    }
}

fn is_http_hls_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return false;
    }
    let path = lower.split(['?', '#']).next().unwrap_or("");
    path.ends_with(".m3u8")
}

/// Select a single muxed variant playlist URL from an HLS multivariant master manifest so
/// `ffplay` opens one stream instead of sequentially downloading segments from every variant
/// during `avformat_find_stream_info` (which otherwise takes 6–16+ s under concurrency and trips
/// Core's start deadline).
///
/// Returns `None` for non-master playlists, playlists with separate `#EXT-X-MEDIA:TYPE=AUDIO`
/// renditions (which need the master playlist for audio muxing), or unsafe non-HTTP(S) URIs.
#[must_use]
pub fn pick_hls_variant(
    master_url: &str,
    manifest: &str,
    max_height: Option<u32>,
    max_bitrate: Option<u32>,
) -> Option<String> {
    let base = reqwest::Url::parse(master_url).ok()?;
    let mut variants: Vec<(u64, Option<u32>, String)> = Vec::new();
    let mut pending: Option<(u64, Option<u32>)> = None;

    for raw_line in manifest.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("#EXT-X-MEDIA:") && line.to_ascii_uppercase().contains("TYPE=AUDIO") {
            return None;
        }
        if let Some(attrs) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            let mut bandwidth = 0_u64;
            let mut height = None;
            for part in attrs.split(',') {
                let part = part.trim();
                if let Some(val) = part.strip_prefix("BANDWIDTH=") {
                    if let Ok(bw) = val.trim().parse::<u64>() {
                        bandwidth = bw;
                    }
                } else if let Some(val) = part.strip_prefix("RESOLUTION=")
                    && let Some((_, h)) = val.trim().split_once(['x', 'X'])
                    && let Ok(parsed) = h.parse::<u32>()
                {
                    height = Some(parsed);
                }
            }
            pending = Some((bandwidth, height));
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        if let Some((bandwidth, height)) = pending.take()
            && let Ok(resolved) = base.join(line)
            && matches!(resolved.scheme(), "http" | "https")
        {
            variants.push((bandwidth, height, resolved.to_string()));
        }
    }

    if variants.len() < 2 {
        return None;
    }

    let h_cap = max_height.unwrap_or(1080);
    let bw_cap = max_bitrate.map_or(
        if max_height.is_some() {
            u64::MAX
        } else {
            4_000_000
        },
        u64::from,
    );

    let best_in_cap = variants
        .iter()
        .filter(|(bw, h, _)| h.is_none_or(|px| px <= h_cap) && *bw <= bw_cap)
        .max_by_key(|(bw, h, _)| (*bw, h.unwrap_or(0)));

    let chosen = best_in_cap.or_else(|| variants.iter().min_by_key(|(bw, _, _)| *bw))?;
    Some(chosen.2.clone())
}

fn resolve_ffplay_hls_variant(
    runtime: &Handle,
    url: &str,
    headers: &BTreeMap<String, String>,
    max_height: Option<u32>,
    max_bitrate: Option<u32>,
) -> Option<String> {
    let url = url.to_owned();
    let headers = headers.clone();
    runtime.block_on(async move {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(2))
            .build()
            .ok()?;
        let mut req = client.get(&url);
        for (k, v) in &headers {
            req = req.header(k, v);
        }
        let resp = req.send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let final_url = resp.url().to_string();
        let bytes = resp.bytes().await.ok()?;
        if bytes.len() > 128 * 1024 {
            return None;
        }
        let manifest = std::str::from_utf8(&bytes).ok()?;
        pick_hls_variant(&final_url, manifest, max_height, max_bitrate)
    })
}

fn clean_header_part(raw: &str) -> String {
    raw.chars()
        .filter(|&c| c != '\r' && c != '\n' && c != '\0')
        .collect()
}

fn format_seconds(ms: u64) -> String {
    let secs = ms / 1000;
    let rem = ms % 1000;
    if rem == 0 {
        format!("{secs}")
    } else {
        format!("{secs}.{rem:03}")
    }
}

fn format_rate(rate_percent: u32) -> String {
    let whole = rate_percent / 100;
    let frac = rate_percent % 100;
    if frac == 0 {
        format!("{whole}")
    } else if frac.is_multiple_of(10) {
        format!("{whole}.{}", frac / 10)
    } else {
        format!("{whole}.{frac:02}")
    }
}

fn build_mpv_args(
    url: &str,
    headers: &BTreeMap<String, String>,
    start_at_ms: u64,
    volume_percent: u32,
    rate_percent: u32,
    ipc_socket: Option<&Path>,
) -> Vec<String> {
    let mut args = vec![String::from("--idle=no"), String::from("--no-terminal")];
    if start_at_ms > 0 {
        args.push(format!("--start={}", format_seconds(start_at_ms)));
    }
    if volume_percent < 100 {
        args.push(format!("--volume={volume_percent}"));
    }
    if rate_percent != 100 {
        args.push(format!("--speed={}", format_rate(rate_percent)));
    }
    if let Some(sock) = ipc_socket {
        args.push(format!("--input-ipc-server={}", sock.display()));
    }
    let mut extra_headers = Vec::new();
    for (k, v) in headers {
        let key = clean_header_part(k);
        let val = clean_header_part(v);
        if key.is_empty() {
            continue;
        }
        if key.eq_ignore_ascii_case("user-agent") {
            args.push(format!("--user-agent={val}"));
        } else if key.eq_ignore_ascii_case("referer") || key.eq_ignore_ascii_case("referrer") {
            args.push(format!("--referrer={val}"));
        } else {
            extra_headers.push(format!("{key}: {val}"));
        }
    }
    if !extra_headers.is_empty() {
        args.push(format!("--http-header-fields={}", extra_headers.join(",")));
    }
    args.push(String::from("--"));
    args.push(url.to_owned());
    args
}

fn build_ffplay_args(
    url: &str,
    headers: &BTreeMap<String, String>,
    start_at_ms: u64,
    volume_percent: u32,
    rate_percent: u32,
) -> Vec<String> {
    let mut args = vec![
        String::from("-autoexit"),
        String::from("-stats"),
        String::from("-loglevel"),
        String::from("info"),
    ];
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        args.extend([
            String::from("-reconnect"),
            String::from("1"),
            String::from("-reconnect_streamed"),
            String::from("1"),
            String::from("-reconnect_delay_max"),
            String::from("2"),
        ]);
        if lower.contains(".m3u8") {
            args.extend([String::from("-seg_max_retry"), String::from("3")]);
        }
    }
    if start_at_ms > 0 {
        args.push(String::from("-ss"));
        args.push(format_seconds(start_at_ms));
    }
    if volume_percent < 100 {
        args.push(String::from("-volume"));
        args.push(volume_percent.to_string());
    }
    if rate_percent != 100 && (50..=200).contains(&rate_percent) {
        args.push(String::from("-af"));
        args.push(format!("atempo={}", format_rate(rate_percent)));
    }
    let mut hdr_block = String::new();
    for (k, v) in headers {
        let key = clean_header_part(k);
        let val = clean_header_part(v);
        if !key.is_empty() {
            hdr_block.push_str(&key);
            hdr_block.push_str(": ");
            hdr_block.push_str(&val);
            hdr_block.push_str("\r\n");
        }
    }
    if !hdr_block.is_empty() {
        args.push(String::from("-headers"));
        args.push(hdr_block);
    }
    args.push(String::from("-i"));
    args.push(url.to_owned());
    args
}

fn build_custom_args(
    url: &str,
    headers: &BTreeMap<String, String>,
    start_at_ms: u64,
    volume_percent: u32,
    rate_percent: u32,
) -> Vec<String> {
    let mut args = Vec::new();
    if start_at_ms > 0 {
        args.push(format!("--start={}", format_seconds(start_at_ms)));
    }
    if volume_percent < 100 {
        args.push(format!("--volume={volume_percent}"));
    }
    if rate_percent != 100 {
        args.push(format!("--speed={}", format_rate(rate_percent)));
    }
    for (k, v) in headers {
        let key = clean_header_part(k);
        let val = clean_header_part(v);
        if !key.is_empty() {
            args.push(format!("--header={key}:{val}"));
        }
    }
    args.push(url.to_owned());
    args
}

#[cfg(unix)]
fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;

    std::fs::metadata(path)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111) != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_file(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|m| m.is_file())
        .unwrap_or(false)
}

fn resolve_executable(candidate: &Path, path_env: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    if candidate.components().count() > 1 || candidate.is_absolute() {
        return is_executable_file(candidate).then(|| candidate.to_path_buf());
    }
    let path_var = path_env?;
    for dir in std::env::split_paths(path_var) {
        let full = dir.join(candidate);
        if is_executable_file(&full) {
            return Some(full);
        }
        #[cfg(windows)]
        if candidate.extension().is_none() {
            let pathext =
                std::env::var("PATHEXT").unwrap_or_else(|_| String::from(".EXE;.CMD;.BAT"));
            for ext in pathext.split(';').filter(|e| !e.is_empty()) {
                let with_ext = dir.join(format!("{}{}", candidate.to_string_lossy(), ext));
                if is_executable_file(&with_ext) {
                    return Some(with_ext);
                }
            }
        }
    }
    None
}

/// Parse one newline-delimited JSON message from `mpv`'s IPC socket into [`DriverEvent`]s.
#[must_use]
pub fn parse_mpv_ipc_line(line: &str) -> Vec<DriverEvent> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
        return Vec::new();
    };
    let mut events = Vec::new();
    if value.get("event").and_then(serde_json::Value::as_str) == Some("end-file") {
        let reason = value
            .get("reason")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("eof");
        if reason == "error" {
            events.push(DriverEvent::Error {
                class: ErrorClass::Network,
            });
        } else {
            events.push(DriverEvent::Ended);
        }
        return events;
    }
    let Some(name) = value.get("name").and_then(serde_json::Value::as_str) else {
        return events;
    };
    match name {
        "time-pos" => {
            if let Some(secs) = value.get("data").and_then(serde_json::Value::as_f64)
                && secs.is_finite()
                && secs >= 0.0
            {
                events.push(DriverEvent::Position {
                    time_ms: (secs * 1000.0) as u64,
                    duration_ms: None,
                    video_width: None,
                    has_picture: None,
                });
            }
        }
        "eof-reached" => {
            if value.get("data").and_then(serde_json::Value::as_bool) == Some(true) {
                events.push(DriverEvent::Ended);
            }
        }
        "track-list" => {
            if let Some(items) = value.get("data").and_then(serde_json::Value::as_array) {
                let mut audio = Vec::new();
                let mut text = Vec::new();
                for item in items {
                    let kind = item
                        .get("type")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("");
                    let Some(id) = item.get("id").and_then(serde_json::Value::as_u64) else {
                        continue;
                    };
                    let track = Track {
                        id: id.to_string(),
                        lang: item
                            .get("lang")
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_owned),
                        label: item
                            .get("title")
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_owned),
                        selected: item
                            .get("selected")
                            .and_then(serde_json::Value::as_bool)
                            .unwrap_or(false),
                    };
                    if kind == "audio" {
                        audio.push(track);
                    } else if kind == "sub" {
                        text.push(track);
                    }
                }
                events.push(DriverEvent::Tracks { audio, text });
            }
        }
        _ => {}
    }
    events
}

/// Parse `Duration: HH:MM:SS.cc` from `ffplay -loglevel info` output into milliseconds.
#[must_use]
pub fn parse_ffplay_duration_ms(line: &str) -> Option<u64> {
    let after = line.split_once("Duration:")?.1.trim_start();
    let token = after.split([',', ' ']).next()?.trim();
    let mut parts = token.split(':');
    let hours: u64 = parts.next()?.parse().ok()?;
    let mins: u64 = parts.next()?.parse().ok()?;
    let secs_part = parts.next()?;
    let (secs_str, frac_str) = secs_part.split_once('.').unwrap_or((secs_part, "0"));
    let secs: u64 = secs_str.parse().ok()?;
    let millis = match frac_str.len() {
        0 => 0,
        1 => frac_str.parse::<u64>().ok()? * 100,
        2 => frac_str.parse::<u64>().ok()? * 10,
        _ => frac_str[..3].parse::<u64>().ok()?,
    };
    Some(
        hours
            .saturating_mul(3_600_000)
            .saturating_add(mins.saturating_mul(60_000))
            .saturating_add(secs.saturating_mul(1_000))
            .saturating_add(millis),
    )
}

/// Parse decoded video width from an `ffplay` `Stream #...: Video: ... 1280x720` line.
#[must_use]
pub fn parse_ffplay_video_width(line: &str) -> Option<u32> {
    let after = line.split_once("Video:")?.1;
    for token in after.split([',', ' ']) {
        let cleaned = token.trim();
        if let Some((w_str, h_str)) = cleaned.split_once('x')
            && !w_str.is_empty()
            && !h_str.is_empty()
            && w_str.chars().all(|c| c.is_ascii_digit())
            && h_str.chars().all(|c| c.is_ascii_digit())
            && let (Ok(w), Ok(h)) = (w_str.parse::<u32>(), h_str.parse::<u32>())
            && w >= 64
            && h >= 64
        {
            return Some(w);
        }
    }
    None
}

/// Parse live playback clock seconds from an `ffplay -stats` line (`1.23 A-V: ...`, `M-A:`, `M-V:`).
#[must_use]
pub fn parse_ffplay_time_ms(line: &str) -> Option<u64> {
    let trimmed = line.trim_start();
    let mut parts = trimmed.split_whitespace();
    let first = parts.next()?;
    let marker = parts.next()?;
    if !matches!(marker, "A-V:" | "M-V:" | "M-A:") {
        return None;
    }
    let secs: f64 = first.parse().ok()?;
    if !secs.is_finite() || secs < 0.0 {
        return None;
    }
    Some((secs * 1000.0) as u64)
}

fn parse_ffplay_start_offset_ms(line: &str) -> Option<u64> {
    let (_, after) = line.split_once("Duration:")?;
    let (_, start_rest) = after.split_once("start:")?;
    let raw = start_rest.trim_start().split(',').next()?.trim();
    let secs: f64 = raw.parse().ok()?;
    if secs.is_finite() && secs > 0.0 {
        Some((secs * 1000.0).round() as u64)
    } else {
        None
    }
}

/// What the player and the listener of one `ffplay` child tell each other.
struct ChildSigns {
    first_frame_seen: Arc<AtomicBool>,
    pause_on_first_frame: Arc<AtomicBool>,
    reported_position_ms: Arc<AtomicU64>,
}

fn spawn_ffplay_stderr_listener(
    mut stderr: std::process::ChildStderr,
    generation: u32,
    report: Arc<dyn Fn(u32, DriverEvent) + Send + Sync + 'static>,
    stop: Arc<AtomicBool>,
    signs: ChildSigns,
    child_slot: Arc<Mutex<Option<Child>>>,
) {
    use std::io::Read as _;

    let ChildSigns {
        first_frame_seen,
        pause_on_first_frame,
        reported_position_ms,
    } = signs;

    std::thread::spawn(move || {
        let mut buf = [0_u8; 512];
        let mut line = Vec::with_capacity(256);
        let mut duration_ms: Option<u64> = None;
        let mut start_offset_ms: u64 = 0;
        let mut video_width: Option<u32> = None;
        let mut first_frame_sent = false;
        let mut last_bucket: Option<u64> = None;

        let mut handle_line = |raw: &str| {
            if duration_ms.is_none() {
                if let Some(dur) = parse_ffplay_duration_ms(raw) {
                    duration_ms = Some(dur);
                    if let Some(offset) = parse_ffplay_start_offset_ms(raw) {
                        start_offset_ms = offset;
                    }
                } else if raw.contains("Duration: N/A") {
                    duration_ms = Some(0);
                }
            }
            if video_width.is_none()
                && let Some(w) = parse_ffplay_video_width(raw)
            {
                video_width = Some(w);
            }
            if let Some(raw_time_ms) = parse_ffplay_time_ms(raw) {
                let time_ms = raw_time_ms.saturating_sub(start_offset_ms);
                reported_position_ms
                    .store(time_ms.min(NO_REPORTED_POSITION - 1), Ordering::Release);
                if !first_frame_sent {
                    first_frame_sent = true;
                    first_frame_seen.store(true, Ordering::Relaxed);
                    report(generation, DriverEvent::FirstFrame);
                }
                let bucket = time_ms / 250;
                if last_bucket != Some(bucket) {
                    last_bucket = Some(bucket);
                    report(
                        generation,
                        DriverEvent::Position {
                            time_ms,
                            duration_ms,
                            video_width,
                            has_picture: video_width.map(|_| true),
                        },
                    );
                }
                if pause_on_first_frame.swap(false, Ordering::Relaxed) {
                    stop.store(true, Ordering::Relaxed);
                    if let Some(mut child) = child_slot
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .take()
                    {
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                }
            }
        };

        loop {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            match stderr.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    for &b in &buf[..n] {
                        if b == b'\r' || b == b'\n' {
                            if !line.is_empty() {
                                let text = String::from_utf8_lossy(&line);
                                handle_line(&text);
                                line.clear();
                            }
                        } else if line.len() < 1024 {
                            line.push(b);
                        }
                    }
                }
                Err(_) => break,
            }
        }
        if !line.is_empty() && !stop.load(Ordering::Relaxed) {
            let text = String::from_utf8_lossy(&line);
            handle_line(&text);
        }
        if !stop.load(Ordering::Relaxed) {
            if first_frame_sent {
                report(generation, DriverEvent::Ended);
            } else {
                report(
                    generation,
                    DriverEvent::Error {
                        class: ErrorClass::Network,
                    },
                );
            }
        }
    });
}

#[cfg(unix)]
fn spawn_mpv_ipc_listener(
    sock: PathBuf,
    generation: u32,
    report: Arc<dyn Fn(u32, DriverEvent) + Send + Sync + 'static>,
    stop: Arc<AtomicBool>,
) {
    use std::io::{BufRead as _, BufReader, Write as _};
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    std::thread::spawn(move || {
        let mut stream = None;
        for _ in 0..40 {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            if let Ok(connected) = UnixStream::connect(&sock) {
                stream = Some(connected);
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let Some(mut writer) = stream else {
            return;
        };
        let _ = writer.write_all(
            b"{\"command\":[\"observe_property\",1,\"time-pos\"]}\n\
              {\"command\":[\"observe_property\",2,\"duration\"]}\n\
              {\"command\":[\"observe_property\",3,\"track-list\"]}\n\
              {\"command\":[\"observe_property\",4,\"eof-reached\"]}\n",
        );
        let Ok(reader_stream) = writer.try_clone() else {
            return;
        };
        let _ = reader_stream.set_read_timeout(Some(Duration::from_millis(250)));
        let mut first_frame_sent = false;
        let mut last_duration_ms: Option<u64> = None;
        let mut last_sec: Option<u64> = None;
        let reader = BufReader::new(reader_stream);
        for line in reader.lines() {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let Ok(text) = line else {
                continue;
            };
            if let Ok(raw) = serde_json::from_str::<serde_json::Value>(&text)
                && raw.get("name").and_then(serde_json::Value::as_str) == Some("duration")
            {
                if let Some(secs) = raw.get("data").and_then(serde_json::Value::as_f64)
                    && secs.is_finite()
                    && secs > 0.0
                {
                    last_duration_ms = Some((secs * 1000.0) as u64);
                } else {
                    last_duration_ms = Some(0);
                }
                continue;
            }
            for event in parse_mpv_ipc_line(&text) {
                match event {
                    DriverEvent::Position { time_ms, .. } => {
                        if !first_frame_sent {
                            first_frame_sent = true;
                            report(generation, DriverEvent::FirstFrame);
                        }
                        let sec = time_ms / 1000;
                        if last_sec != Some(sec) {
                            last_sec = Some(sec);
                            report(
                                generation,
                                DriverEvent::Position {
                                    time_ms,
                                    duration_ms: last_duration_ms,
                                    video_width: None,
                                    has_picture: None,
                                },
                            );
                        }
                    }
                    other => report(generation, other),
                }
            }
        }
    });
}

#[cfg(not(unix))]
fn spawn_mpv_ipc_listener(
    _sock: PathBuf,
    _generation: u32,
    _report: Arc<dyn Fn(u32, DriverEvent) + Send + Sync + 'static>,
    _stop: Arc<AtomicBool>,
) {
}

#[cfg(unix)]
fn next_ipc_socket_path() -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    std::env::temp_dir().join(format!("streams-mpv-{}-{ts}-{n}.sock", std::process::id()))
}
