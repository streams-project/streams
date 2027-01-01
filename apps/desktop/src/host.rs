//! The host: it steps the core and performs each effect with what a desktop has.
//!
//! The core is a Rust library here, so it is linked and stepped directly. The offline layer sits
//! around it, which is what makes the store port matter on a machine that has a disk.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use contract::Body;
use contract::api::PROFILE_HEADER;
use contract::client::{CoreMode, DeviceClass, Form};
use contract::core_msg::{
    BodyTarget, CoreConfig, CoreConfigTag, CoreIn, CoreOut, Effect, EffectBody, Event, EventBody,
    HttpMethod, LayerConfig, RouteTarget, ScreenBody, SecretOp, StoreOp, TimerOp, View,
};
use contract::error::Notice;
use core_rules::{Step, Wire};
use offline::Machine;
use rand::Rng as _;
use tokio::runtime::{Builder, Runtime};
use tokio::task::JoinHandle;

use crate::adapters::{FileSecrets, FileStore, HttpNetwork, SubprocessPlayer};
use crate::ports::{Answer, Call, ETAG, Network, Player, Secrets, Store};

/// The app word every request carries. It names this family, not a product: the brand is not in
/// this code and the shell passes everything the brand decides.
pub const APP: &str = "desktop";

/// How many times one turn lets the core answer itself before the host stops. The other hosts hold
/// the same figure.
const STEPS: usize = 64;

/// Where the secrets and the layer's own files sit under the folder the shell names.
const SECRETS: &str = "secrets";
const STORE: &str = "store";

/// Untracked deployment manifest written at the repository root by `launcher`.
pub const DEPLOYMENT_FILE: &str = "deployment.json";

/// Why a deployment server address could not be loaded from `deployment.json`.
#[derive(Debug, PartialEq, Eq)]
pub enum DeploymentError {
    Io(String),
    Json(String),
    MissingServer,
}

impl std::fmt::Display for DeploymentError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(out, "could not read {DEPLOYMENT_FILE}: {error}"),
            Self::Json(error) => write!(out, "{DEPLOYMENT_FILE} is not valid JSON: {error}"),
            Self::MissingServer => write!(out, "{DEPLOYMENT_FILE} has no non-empty server"),
        }
    }
}

impl std::error::Error for DeploymentError {}

/// Reads the server address from `<root>/deployment.json`, validates it is non-empty, and trims
/// trailing slashes.
///
/// # Errors
/// Returns [`DeploymentError`] if `deployment.json` cannot be read, is invalid JSON, or has a
/// missing or empty `server` string.
pub fn server_from_deployment(root: &Path) -> Result<String, DeploymentError> {
    let text = std::fs::read_to_string(root.join(DEPLOYMENT_FILE))
        .map_err(|error| DeploymentError::Io(error.to_string()))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| DeploymentError::Json(error.to_string()))?;
    let server = value
        .get("server")
        .and_then(serde_json::Value::as_str)
        .map(|raw| raw.trim().trim_end_matches('/'))
        .filter(|trimmed| !trimmed.is_empty())
        .ok_or(DeploymentError::MissingServer)?;
    Ok(server.to_owned())
}

/// What the shell tells this host. Nothing here is a setting a viewer sees: a brand's name, its
/// folder and its server are the shell's to resolve, exactly as `launcher` resolves them today.
pub struct Settings {
    /// Where every request goes. The core only ever names a path.
    pub server: String,
    /// Where this host writes. Everything it writes stays under it.
    pub data_dir: PathBuf,
    /// Bytes the offline layer may keep. 0 keeps nothing across a restart.
    pub storage_bytes: u64,
}

impl Settings {
    /// Builds host settings with the server address read from `<root>/deployment.json`.
    ///
    /// # Errors
    /// Returns [`DeploymentError`] if `deployment.json` cannot be read or has no valid `server`.
    pub fn from_deployment(
        root: &Path,
        data_dir: PathBuf,
        storage_bytes: u64,
    ) -> Result<Self, DeploymentError> {
        Ok(Self {
            server: server_from_deployment(root)?,
            data_dir,
            storage_bytes,
        })
    }
}

/// The ports this crate names, filled. `Host::open` fills them with what a desktop has; a test
/// fills them with what it wants to watch. `ports.rs` says why `reel` is not among them.
pub struct Ports {
    pub network: Box<dyn Network>,
    pub secrets: Box<dyn Secrets>,
    pub store: Box<dyn Store>,
    pub player: Box<dyn Player>,
}

/// Why a host did not open.
#[derive(Debug)]
pub enum Opening {
    /// No runtime for the network port and the timers.
    Runtime(std::io::Error),
    /// This machine's TLS could not be made ready, so no request could ever go out.
    Tls(reqwest::Error),
    /// The core refused the config this host wrote. A bug here, not a fault of the machine.
    Config,
}

impl std::fmt::Display for Opening {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Runtime(error) => write!(out, "no runtime: {error}"),
            Self::Tls(error) => write!(out, "no tls: {error}"),
            Self::Config => write!(out, "the core refused this host's config"),
        }
    }
}

impl std::error::Error for Opening {}

/// The answer to a request a surface prepared itself, by the id it gave the event. Status 0 means
/// no answer came at all. The core keeps the tokens and reads only an error body, so a surface that
/// asks for something of its own reads it here.
#[derive(Clone, Debug)]
pub struct Reply {
    pub request: String,
    pub status: u32,
    /// On [`WIRE`].
    pub body: Vec<u8>,
    /// Round-trip duration in milliseconds measured by the host when known.
    pub elapsed_ms: u32,
}

/// What one turn of the core left for a surface to draw. Every part is a contract type or an
/// answer named by the request that asked for it, so nothing here is invented: a surface merges
/// the views in order and matches a page or a reply by the id it used.
#[derive(Debug, Default)]
pub struct Turn {
    /// Changed screen state, oldest first. A part that is absent did not change.
    pub views: Vec<View>,
    /// Page bodies the core or the layer marked for a screen, each named by its request.
    pub pages: Vec<ScreenBody>,
    /// Answers to requests a surface prepared with `Action::Request`.
    pub replies: Vec<Reply>,
    /// One time notices.
    pub notices: Vec<Notice>,
    /// Addresses the core opened by itself.
    pub opens: Vec<RouteTarget>,
    /// Driver telemetry events (`Position`, `Tracks`, `FirstFrame`, `Ended`, `Error`) processed
    /// during this turn so the surface can synchronize clock and track selectors.
    pub driver_events: Vec<contract::driver::DriverEvent>,
    /// How long until the host steps the core again. Absent means no wake. The core names a
    /// monotonic instant on a clock only this host holds, so the wait is handed over instead of
    /// the instant: a surface has no way to read that clock.
    pub wake_in: Option<Duration>,
}

/// What an adapter hands back from another thread.
enum Back {
    Event(Event),
    Page(ScreenBody),
    Reply(Reply),
    /// The answer to a read made for a profile, and the scope that was in use.
    ReplyIn(Option<String>, Reply),
    Wake,
}

/// Thread-safe handle that wakes a blocked [`Host::wait_or_idle`] call immediately when external
/// shell events (such as native window input, resize, or close) arrive.
#[derive(Clone)]
pub struct HostWaker {
    tx: Sender<Back>,
}

impl HostWaker {
    /// Wake the host event loop without busy-polling.
    pub fn wake(&self) {
        let _ = self.tx.send(Back::Wake);
    }
}

pub struct Host {
    machine: Machine,
    server: String,
    network: Box<dyn Network>,
    secrets: Box<dyn Secrets>,
    store: Box<dyn Store>,
    player: Box<dyn Player>,
    runtime: Runtime,
    timers: HashMap<String, JoinHandle<()>>,
    started: Instant,
    back: Sender<Back>,
    inbox: Receiver<Back>,
    local_generation: u32,
    local_open: bool,
    last_session_scope: Option<String>,
}

impl Host {
    /// Open the core with what this desktop has.
    ///
    /// # Errors
    /// No runtime, no TLS, or a config the core refused.
    pub fn open(settings: &Settings) -> Result<Self, Opening> {
        let runtime = runtime()?;
        let network = HttpNetwork::new(runtime.handle().clone()).map_err(Opening::Tls)?;
        let ports = Ports {
            network: Box::new(network),
            secrets: Box::new(FileSecrets::new(settings.data_dir.join(SECRETS))),
            store: Box::new(FileStore::new(settings.data_dir.join(STORE))),
            player: Box::new(SubprocessPlayer::detect().on(runtime.handle().clone())),
        };
        Self::new(settings, runtime, ports)
    }

    /// Open the core with ports a caller filled.
    ///
    /// # Errors
    /// No runtime, or a config the core refused.
    pub fn with_ports(settings: &Settings, ports: Ports) -> Result<Self, Opening> {
        Self::new(settings, runtime()?, ports)
    }

    fn new(settings: &Settings, runtime: Runtime, ports: Ports) -> Result<Self, Opening> {
        let machine = Machine::open_with(config(settings), WIRE).map_err(|_| Opening::Config)?;
        let (back, inbox) = channel();
        let Ports {
            network,
            secrets,
            store,
            mut player,
        } = ports;
        let driver_tx = back.clone();
        player.listen(Box::new(move |generation, event| {
            let _ = driver_tx.send(Back::Event(Event {
                id: None,
                body: EventBody::Driver { generation, event },
            }));
        }));
        Ok(Self {
            machine,
            server: settings.server.trim_end_matches('/').to_owned(),
            network,
            secrets,
            store,
            player,
            runtime,
            timers: HashMap::new(),
            started: Instant::now(),
            back,
            inbox,
            local_generation: 0x8000_0000,
            local_open: false,
            last_session_scope: None,
        })
    }

    /// Close any active local-file offline playback directly on the player driver.
    pub fn close_local_file(&mut self) {
        if self.local_open {
            self.local_open = false;
            self.player.command(contract::driver::DriverCommand::Close);
        }
    }

    /// Set how loud the player is. The core keeps no volume: it is this machine's own.
    pub fn volume(&mut self, percent: u32) {
        self.player
            .command(contract::driver::DriverCommand::Volume { percent });
    }

    /// Open a verified local `file:///` offline download directly on the native player driver.
    ///
    /// Returns `false` if `url` is not a `file://` URI. Any running stream session is closed first
    /// so online and offline playback never collide.
    pub fn open_local_file(&mut self, url: &str) -> bool {
        if !url.starts_with("file://") {
            return false;
        }
        self.close_local_file();
        let _ = self.step(vec![Event {
            id: None,
            body: EventBody::Action {
                action: contract::core_msg::Action::Stop,
            },
        }]);
        self.local_generation = self.local_generation.wrapping_add(1).max(0x8000_0000);
        self.local_open = true;
        self.player.command(contract::driver::DriverCommand::Open {
            url: url.to_owned(),
            headers: BTreeMap::new(),
            start_at_ms: 0,
            generation: self.local_generation,
            max_height: None,
            max_bitrate: None,
            key: None,
        });
        true
    }

    /// Hand the core these events and run it until nothing more can be answered at once. An empty
    /// list is how a run begins and how a wake is served.
    pub fn step(&mut self, events: Vec<Event>) -> Turn {
        let mut turn = Turn::default();
        self.pump(events, &mut turn);
        turn
    }

    /// Deliver a driver event directly into the core for `generation` and return the resulting turn.
    pub fn driver(&mut self, generation: u32, event: contract::driver::DriverEvent) -> Turn {
        self.step(vec![Event {
            id: None,
            body: EventBody::Driver { generation, event },
        }])
    }

    /// Cloneable handle that wakes [`Self::wait_or_idle`] from a UI or input thread.
    #[must_use]
    pub fn waker(&self) -> HostWaker {
        HostWaker {
            tx: self.back.clone(),
        }
    }

    /// Take whatever the adapters have handed back and step on it. Nothing waits.
    pub fn drain(&mut self) -> Turn {
        let back: Vec<Back> = self.inbox.try_iter().collect();
        self.run(back)
    }

    /// Wait up to `within` for the first thing an adapter hands back, then take the rest of what
    /// is there and step on all of it. A wake that nothing answers still steps the core, which is
    /// what `Turn::wake_in` asked for.
    pub fn wait(&mut self, within: Duration) -> Turn {
        let mut back = Vec::new();
        if let Ok(first) = self.inbox.recv_timeout(within) {
            back.push(first);
            back.extend(self.inbox.try_iter());
        }
        self.run(back)
    }

    /// Block until an adapter event, core wake deadline, or [`HostWaker::wake`] arrives.
    ///
    /// When `within` is `None`, blocks indefinitely with zero polling until woken. Returns `None`
    /// when woken solely by [`HostWaker::wake`] before any timer expires so callers keep their
    /// existing wake deadline without issuing a redundant empty core step.
    pub fn wait_or_idle(&mut self, within: Option<Duration>) -> Option<Turn> {
        let mut back = Vec::new();
        let timed_out = match within {
            Some(limit) => match self.inbox.recv_timeout(limit) {
                Ok(first) => {
                    back.push(first);
                    back.extend(self.inbox.try_iter());
                    false
                }
                Err(_) => true,
            },
            None => match self.inbox.recv() {
                Ok(first) => {
                    back.push(first);
                    back.extend(self.inbox.try_iter());
                    false
                }
                Err(_) => return None,
            },
        };
        let has_host_work = back.iter().any(|msg| !matches!(msg, Back::Wake));
        if !has_host_work && !timed_out {
            return None;
        }
        Some(self.run(back))
    }

    fn run(&mut self, back: Vec<Back>) -> Turn {
        let mut turn = Turn::default();
        let mut events = Vec::new();
        let mut asked = Vec::new();
        for message in back {
            match message {
                Back::Event(event) => events.push(event),
                Back::Page(page) => turn.pages.push(page),
                Back::Reply(reply) => turn.replies.push(reply),
                Back::ReplyIn(scope, reply) => asked.push((scope, reply)),
                Back::Wake => {}
            }
        }
        self.pump(events, &mut turn);
        // Judged after the step, which may have entered another profile: what was read for the one
        // before is nobody's, so whoever asked hears that no answer came.
        for (scope, reply) in asked {
            turn.replies.push(if scope == self.last_session_scope {
                reply
            } else {
                Reply {
                    status: 0,
                    body: Vec::new(),
                    ..reply
                }
            });
        }
        turn
    }

    fn pump(&mut self, events: Vec<Event>, turn: &mut Turn) {
        let mut events = events;
        for _ in 0..STEPS {
            for event in &events {
                if self.local_open {
                    let should_close = matches!(
                        &event.body,
                        EventBody::EndedElsewhere
                            | EventBody::Action {
                                action: contract::core_msg::Action::Stop
                                    | contract::core_msg::Action::Play { .. }
                                    | contract::core_msg::Action::EnterProfile { .. }
                                    | contract::core_msg::Action::SignOut { .. },
                            }
                    );
                    if should_close {
                        self.close_local_file();
                    }
                }
                if let EventBody::Driver { generation, event } = &event.body {
                    // Ignore events from a closed local playback generation.
                    if !(*generation >= 0x8000_0000
                        && (!self.local_open || *generation != self.local_generation))
                    {
                        turn.driver_events.push(event.clone());
                    }
                }
            }
            let input = self.input(events);
            let out = self.machine.step(input);
            events = self.apply(out, turn);
            if events.is_empty() {
                return;
            }
        }
        eprintln!("warn host.turn.long the core answered itself {STEPS} times in one turn");
    }

    fn input(&self, events: Vec<Event>) -> CoreIn {
        CoreIn {
            contract: contract::version::WireDate::default(),
            tag: contract::core_msg::CoreInTag::default(),
            now_ms: u64::try_from(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis(),
            )
            .unwrap_or(u64::MAX),
            mono_ms: self.mono_ms(),
            events,
        }
    }

    /// This host's monotonic clock, the one the core's times are named on. Nothing public reads
    /// it: a wake leaves as a `Duration` instead, so no caller needs it.
    fn mono_ms(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn apply(&mut self, out: CoreOut, turn: &mut Turn) -> Vec<Event> {
        let CoreOut {
            mut effects,
            view,
            next_wake_ms,
            ..
        } = out;
        if let Some(view) = view {
            if let Some(gate) = &view.gate
                && gate.ask
            {
                self.close_local_file();
            }
            if let Some(session) = &view.session {
                let next_scope = if session.state == contract::core_msg::SessionState::SignedIn {
                    session.scope.clone().or_else(|| session.profile.clone())
                } else {
                    None
                };
                if next_scope != self.last_session_scope {
                    self.last_session_scope = next_scope;
                    self.close_local_file();
                    // A surface takes every view before every page. What was handed on up to here,
                    // in this step too, was asked for in the scope that is left: the next one's
                    // pages are asked for by this step and come in a later one.
                    turn.pages.clear();
                    effects.retain(|effect| {
                        !matches!(&effect.body, EffectBody::View { body: Some(_), .. })
                    });
                }
            }
            turn.views.push(view);
        }
        turn.wake_in = next_wake_ms.map(|at| {
            let now = self.mono_ms();
            Duration::from_millis(at.saturating_sub(now))
        });
        let mut results = Vec::new();
        for effect in effects {
            self.perform(effect, turn, &mut results);
        }
        results
    }

    fn perform(&mut self, effect: Effect, turn: &mut Turn, results: &mut Vec<Event>) {
        let Effect { id, body } = effect;
        match body {
            EffectBody::Http {
                method,
                path,
                headers,
                body,
                deadline_ms,
                to,
                ..
            } => {
                let carried_token = headers.contains_key("Authorization");
                // A read made for a profile, and the scope it was made in.
                let asked_in = (method == HttpMethod::Get && headers.contains_key(PROFILE_HEADER))
                    .then(|| self.last_session_scope.clone());
                let call = Call {
                    method,
                    url: format!("{}{path}", self.server),
                    headers,
                    body: body.map(|body| body.0),
                    deadline_ms,
                };
                let back = self.back.clone();
                let sent_at = Instant::now();
                self.network.send(
                    call,
                    Box::new(move |answer| {
                        let elapsed_ms =
                            u32::try_from(sent_at.elapsed().as_millis()).unwrap_or(u32::MAX);
                        for message in messages(id, to, carried_token, elapsed_ms, answer) {
                            let message = match (message, &asked_in) {
                                (Back::Reply(reply), Some(scope)) => {
                                    Back::ReplyIn(scope.clone(), reply)
                                }
                                (message, _) => message,
                            };
                            let _ = back.send(message);
                        }
                    }),
                );
            }
            EffectBody::Secret { op, name, value } => {
                results.push(answered(id, self.secret(op, &name, value)));
            }
            EffectBody::Store { op, key, value } => {
                results.push(answered(id, self.stored(op, key, value)));
            }
            EffectBody::Timer { op, after_ms } => self.timer(id, op, after_ms),
            // Nothing is answered, because nothing can be: the core allocates a player effect's
            // id and registers it in no waiting map, so `fn unsupported`
            // (`platform/core/src/lib.rs:824`) would look it up in `secrets` and `net`, match
            // neither and drop the event. What rescues a play on a host with no driver is the
            // start deadline the core arms by itself.
            EffectBody::Player { command } => self.player.command(command),
            EffectBody::View { notice, body } => {
                if let Some(notice) = notice {
                    turn.notices.push(notice);
                }
                if let Some(body) = body {
                    turn.pages.push(body);
                }
            }
            EffectBody::Open { target } => turn.opens.push(target),
            EffectBody::Log {
                level,
                code,
                detail,
            } => eprintln!("{level:?} {code} {}", detail.unwrap_or_default()),
            _ => results.push(answered(id, EventBody::Unsupported)),
        }
    }

    fn secret(&self, op: SecretOp, name: &str, value: Option<Body>) -> EventBody {
        match op {
            SecretOp::Get => EventBody::SecretDone {
                value: self.secrets.get(name).map(Body),
            },
            SecretOp::Put => {
                let value = value.unwrap_or_default();
                if self.secrets.put(name, value.as_bytes()) {
                    EventBody::SecretDone { value: None }
                } else {
                    EventBody::Unsupported
                }
            }
            _ => {
                self.secrets.delete(name);
                EventBody::SecretDone { value: None }
            }
        }
    }

    fn stored(&self, op: StoreOp, key: Option<String>, value: Option<Body>) -> EventBody {
        let key = key.unwrap_or_default();
        match op {
            StoreOp::Get => EventBody::StoreDone {
                value: self.store.get(&key).map(Body),
                keys: Vec::new(),
            },
            StoreOp::Put => {
                let value = value.unwrap_or_default();
                if self.store.put(&key, value.as_bytes()) {
                    EventBody::StoreDone {
                        value: None,
                        keys: Vec::new(),
                    }
                } else {
                    EventBody::Unsupported
                }
            }
            StoreOp::List => EventBody::StoreDone {
                value: None,
                keys: self.store.keys(&key),
            },
            _ => {
                self.store.delete(&key);
                EventBody::StoreDone {
                    value: None,
                    keys: Vec::new(),
                }
            }
        }
    }

    fn timer(&mut self, id: String, op: TimerOp, after_ms: Option<u64>) {
        // A timer that has fired holds nothing worth keeping, and the ids never repeat, so the
        // finished ones go here rather than growing for as long as the app runs.
        self.timers.retain(|_, running| !running.is_finished());
        if let Some(old) = self.timers.remove(&id) {
            old.abort();
        }
        if op == TimerOp::Clear {
            return;
        }
        let back = self.back.clone();
        let key = id.clone();
        let after = Duration::from_millis(after_ms.unwrap_or(0));
        let running = self.runtime.spawn(async move {
            tokio::time::sleep(after).await;
            let _ = back.send(Back::Event(answered(key, EventBody::TimerFired)));
        });
        self.timers.insert(id, running);
    }
}

fn runtime() -> Result<Runtime, Opening> {
    Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(Opening::Runtime)
}

fn answered(id: String, body: EventBody) -> Event {
    Event { id: Some(id), body }
}

/// What an answer means to the core, to a surface that prepared the request, and to a screen when
/// the body was going to one.
fn messages(
    id: String,
    to: BodyTarget,
    carried_token: bool,
    elapsed_ms: u32,
    answer: Answer,
) -> Vec<Back> {
    match answer {
        Answer::NoReply { reason } => vec![
            Back::Reply(Reply {
                request: id.clone(),
                status: 0,
                body: Vec::new(),
                elapsed_ms,
            }),
            Back::Event(answered(id, EventBody::HttpFailed { reason })),
        ],
        Answer::Reply { status, etag, body } => {
            let good = (200..300).contains(&status);
            let to_screen = to == BodyTarget::Screen && good;
            let mut headers = BTreeMap::new();
            if let Some(etag) = etag {
                headers.insert(ETAG.to_owned(), etag);
            }
            let mut out = Vec::new();
            if to_screen {
                out.push(Back::Page(ScreenBody {
                    request: id.clone(),
                    body: Body(body.clone()),
                    stale: false,
                }));
            }
            // The core answers this 401 by refreshing and sending the same id again, so whoever
            // prepared the request waits for that answer. Handing it on now would show a signed in
            // viewer a refusal, and asking again from a surface would be a second request.
            if status != 401 || !carried_token {
                out.push(Back::Reply(Reply {
                    request: id.clone(),
                    status,
                    body: body.clone(),
                    elapsed_ms,
                }));
            }
            out.push(Back::Event(answered(
                id,
                EventBody::HttpDone {
                    status,
                    headers,
                    body: (!to_screen && !body.is_empty()).then_some(Body(body)),
                },
            )));
            out
        }
    }
}

/// Hex digits from the machine's own randomness. The seed is the only random input the core ever
/// gets, and the boot id has to change whenever monotonic time restarts, which on a desktop is
/// once per run of the process.
fn hex(bytes: usize) -> String {
    let mut source = rand::rng();
    let mut digits = String::with_capacity(bytes * 2);
    for byte in (0..bytes).map(|_| source.random::<u8>()) {
        digits.push(char::from_digit(u32::from(byte >> 4), 16).unwrap_or('0'));
        digits.push(char::from_digit(u32::from(byte & 15), 16).unwrap_or('0'));
    }
    digits
}

/// The wire this host speaks, through the core and for every answer a surface reads itself
/// (decision 82): protobuf.
pub const WIRE: Wire = Wire::Proto;

/// The core's config, with a `layer` that turns the offline layer on. The core never reads that
/// field, so it never learns the layer is there.
///
/// No capability card is sent. A card has to state the screen in pixels and what the player opens,
/// and this host has neither a window nor a player; a card full of zeros would make the server
/// filter on figures nobody measured. Every other family sends none either.
fn config(settings: &Settings) -> CoreConfig {
    CoreConfig {
        contract: contract::version::WireDate::default(),
        tag: CoreConfigTag::default(),
        class: DeviceClass::Desktop,
        form: Form::Desktop,
        mode: CoreMode::Local,
        app: APP.to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        os: std::env::consts::OS.to_owned(),
        seed: hex(16),
        card: None,
        layer: Some(LayerConfig {
            boot_id: hex(8),
            storage_bytes: settings.storage_bytes,
            downloads_only: false,
        }),
    }
}

#[cfg(test)]
mod tests {
    use contract::core_msg::{BodyTarget, EventBody, NoAnswerReason};

    use super::{
        Answer, Back, DEPLOYMENT_FILE, DeploymentError, Reply, Settings, config, messages,
        server_from_deployment,
    };

    /// What one answer turned into: the page, the reply, and the event the core was given.
    fn parts(
        to: BodyTarget,
        carried_token: bool,
        answer: Answer,
    ) -> (Option<String>, Option<Reply>, Option<EventBody>) {
        let mut page = None;
        let mut reply = None;
        let mut event = None;
        for message in messages(String::from("ask-1"), to, carried_token, 12, answer) {
            match message {
                Back::Page(body) => {
                    assert_eq!(body.request, "ask-1");
                    assert!(!body.stale);
                    page = body.body.into_text();
                }
                Back::Reply(one) => {
                    assert_eq!(one.request, "ask-1");
                    reply = Some(one);
                }
                Back::Event(one) => {
                    assert_eq!(one.id.as_deref(), Some("ask-1"));
                    event = Some(one.body);
                }
                Back::ReplyIn(..) | Back::Wake => {}
            }
        }
        (page, reply, event)
    }

    fn reply(status: u32, text: &str) -> Answer {
        Answer::Reply {
            status,
            etag: Some(String::from("\"w-7\"")),
            body: text.as_bytes().to_vec(),
        }
    }

    #[test]
    fn a_body_for_the_core_reaches_the_core_and_whoever_asked() {
        let (page, reply, event) = parts(BodyTarget::Core, false, reply(200, "{\"ok\":1}"));
        assert_eq!(page, None);
        assert_eq!(
            reply.map(|one| (one.status, one.body)),
            Some((200, b"{\"ok\":1}".to_vec()))
        );
        match event {
            Some(EventBody::HttpDone {
                status,
                headers,
                body,
            }) => {
                assert_eq!(status, 200);
                assert_eq!(headers.get("etag").map(String::as_str), Some("\"w-7\""));
                assert_eq!(
                    body.as_ref().and_then(contract::Body::as_text),
                    Some("{\"ok\":1}")
                );
            }
            other => panic!("the core was given {other:?}"),
        }
    }

    #[test]
    fn a_body_for_a_screen_goes_to_the_screen_and_not_into_the_core() {
        let (page, reply, event) =
            parts(BodyTarget::Screen, false, reply(200, "{\"sections\":[]}"));
        assert_eq!(page.as_deref(), Some("{\"sections\":[]}"));
        assert!(reply.is_some());
        match event {
            Some(EventBody::HttpDone { body, .. }) => assert_eq!(body, None),
            other => panic!("the core was given {other:?}"),
        }
    }

    #[test]
    fn a_refusal_marked_for_a_screen_still_reaches_the_core_whole() {
        // Every status outside 200 to 299 is the core's: it reads the error code.
        let (page, _, event) = parts(BodyTarget::Screen, false, reply(409, "{\"code\":\"busy\"}"));
        assert_eq!(page, None);
        match event {
            Some(EventBody::HttpDone { status, body, .. }) => {
                assert_eq!(status, 409);
                assert_eq!(
                    body.as_ref().and_then(contract::Body::as_text),
                    Some("{\"code\":\"busy\"}")
                );
            }
            other => panic!("the core was given {other:?}"),
        }
    }

    #[test]
    fn a_401_on_a_request_that_carried_a_token_waits_for_the_core_to_refresh() {
        let (_, held, event) = parts(BodyTarget::Core, true, reply(401, "{}"));
        assert!(
            held.is_none(),
            "a signed in viewer would have been shown a refusal"
        );
        assert!(matches!(
            event,
            Some(EventBody::HttpDone { status: 401, .. })
        ));
    }

    #[test]
    fn a_401_on_a_request_that_carried_no_token_is_the_answer_to_whoever_asked() {
        let (_, held, _) = parts(BodyTarget::Core, false, reply(401, "{}"));
        assert_eq!(held.map(|one| one.status), Some(401));
    }

    #[test]
    fn no_answer_at_all_is_told_to_whoever_asked_as_status_0() {
        let (page, held, event) = parts(
            BodyTarget::Screen,
            true,
            Answer::NoReply {
                reason: NoAnswerReason::Timeout,
            },
        );
        assert_eq!(page, None);
        assert_eq!(
            held.map(|one| (one.status, one.body)),
            Some((0, Vec::new()))
        );
        assert!(matches!(
            event,
            Some(EventBody::HttpFailed {
                reason: NoAnswerReason::Timeout
            })
        ));
    }

    fn settings() -> Settings {
        Settings {
            server: String::from("http://127.0.0.1:8080"),
            data_dir: std::path::PathBuf::from("."),
            storage_bytes: 1_000_000,
        }
    }

    #[test]
    fn the_config_says_desktop_class_and_desktop_form() {
        let read = serde_json::to_value(config(&settings())).expect("the config is well formed");
        assert_eq!(read["class"], "desktop");
        assert_eq!(read["form"], "desktop");
        assert_eq!(read["mode"], "local");
        assert_eq!(read["app"], "desktop");
        assert_eq!(read["card"], serde_json::Value::Null);
        assert_eq!(read["layer"]["storage_bytes"], 1_000_000);
        assert_eq!(read["seed"].as_str().map(str::len), Some(32));
    }

    #[test]
    fn every_run_gets_its_own_seed_and_boot_id() {
        let one = serde_json::to_value(config(&settings())).expect("one");
        let two = serde_json::to_value(config(&settings())).expect("two");
        assert_ne!(one["seed"], two["seed"]);
        assert_ne!(one["layer"]["boot_id"], two["layer"]["boot_id"]);
    }

    #[test]
    fn server_from_deployment_reads_valid_json_trims_slashes_and_rejects_bad_inputs() {
        let root = std::env::temp_dir().join(format!("desktop-deployment-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("temp dir");

        assert!(matches!(
            server_from_deployment(&root),
            Err(DeploymentError::Io(_))
        ));

        let manifest = root.join(DEPLOYMENT_FILE);
        std::fs::write(&manifest, "{not json").expect("write");
        assert!(matches!(
            server_from_deployment(&root),
            Err(DeploymentError::Json(_))
        ));

        for bad in [
            "{}",
            r#"{"server": 42}"#,
            r#"{"server": ""}"#,
            r#"{"server": "   ///"}"#,
        ] {
            std::fs::write(&manifest, bad).expect("write");
            assert_eq!(
                server_from_deployment(&root),
                Err(DeploymentError::MissingServer),
                "for {bad}"
            );
        }

        std::fs::write(
            &manifest,
            r#"{"server": "  https://example.test///  ", "bound": "2026-11-16"}"#,
        )
        .expect("write");
        let loaded =
            Settings::from_deployment(&root, root.join("data"), 4096).expect("valid deployment");
        assert_eq!(loaded.server, "https://example.test");
        assert_eq!(loaded.data_dir, root.join("data"));
        assert_eq!(loaded.storage_bytes, 4096);

        let _ = std::fs::remove_dir_all(&root);
    }
}
