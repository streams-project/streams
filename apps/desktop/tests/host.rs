//! The host, with the ports filled by this test. What is proved here is the wiring: which port is
//! asked in which order, and what one turn hands a surface. The core's own rules are proved
//! against the core in `platform/kit/core`, not again here.

use contract::account::SignedIn;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use contract::core_msg::{Action, Event, EventBody, HttpMethod, Target};
use contract::screen::Screen;
use desktop::{
    Answer, Ask, BuiltinGame, Call, DesktopGamesRunner, Done, FileStore, GameKey, Host, Network,
    NoPlayer, Ports, Secrets, Settings, Store, Surface, Turn, WIRE, Window,
};

const SERVER: &str = "http://127.0.0.1:1";

/// Every port call, in the order they were made.
#[derive(Clone, Default)]
struct Seen(Arc<Mutex<Vec<String>>>);

impl Seen {
    fn add(&self, line: String) {
        self.0.lock().expect("the list").push(line);
    }

    fn all(&self) -> Vec<String> {
        self.0.lock().expect("the list").clone()
    }
}

/// The header names the core itself wrote, per request, in the order the requests were made.
/// `Seen` records what this crate asked a port to do; this records what the core put on the wire,
/// which is a different thing and the only thing the last test in this file will accept.
#[derive(Clone)]
struct Wire {
    path: String,
    /// The header names, as the core spelled them.
    names: Vec<String>,
}

#[derive(Clone, Default)]
struct Wrote(Arc<Mutex<Vec<Wire>>>);

impl Wrote {
    fn add(&self, path: String, names: Vec<String>) {
        self.0.lock().expect("the list").push(Wire { path, names });
    }

    fn count(&self) -> usize {
        self.0.lock().expect("the list").len()
    }

    /// The requests made after `from`, which is how one step's requests are told apart from the
    /// ones the core made before it.
    fn since(&self, from: usize) -> Vec<Wire> {
        self.0.lock().expect("the list")[from..].to_vec()
    }
}

/// A network that answers from a short script and records every path. A path with no line in the
/// script is answered 503, which is an answer the core knows how to carry.
struct Scripted {
    seen: Seen,
    wrote: Wrote,
    lines: Vec<(&'static str, u32, Vec<u8>)>,
}

impl Network for Scripted {
    fn send(&self, call: Call, done: Done) {
        let path = call
            .url
            .strip_prefix(SERVER)
            .unwrap_or(&call.url)
            .to_owned();
        self.seen.add(format!("net {path}"));
        self.wrote
            .add(path.clone(), call.headers.keys().cloned().collect());
        let found = self.lines.iter().find(|(at, _, _)| *at == path);
        let (status, body) = found.map_or((503, Vec::new()), |(_, status, body)| {
            (*status, body.clone())
        });
        done(Answer::Reply {
            status,
            etag: None,
            body,
        });
    }

    fn watch(&self, _changed: Box<dyn Fn(bool) + Send + Sync + 'static>) {}
}

/// A network that never answers, which is a dead server rather than a refusing one.
struct Silent;

impl Network for Silent {
    fn send(&self, _call: Call, done: Done) {
        done(Answer::NoReply {
            reason: contract::core_msg::NoAnswerReason::Offline,
        });
    }

    fn watch(&self, _changed: Box<dyn Fn(bool) + Send + Sync + 'static>) {}
}

struct Keys {
    seen: Seen,
    writes: bool,
}

impl Secrets for Keys {
    fn get(&self, name: &str) -> Option<Vec<u8>> {
        self.seen.add(format!("secret get {name}"));
        None
    }

    fn put(&self, name: &str, _value: &[u8]) -> bool {
        self.seen.add(format!("secret put {name}"));
        self.writes
    }

    fn delete(&self, name: &str) {
        self.seen.add(format!("secret delete {name}"));
    }
}

struct Files {
    seen: Seen,
}

impl Store for Files {
    fn get(&self, key: &str) -> Option<Vec<u8>> {
        self.seen.add(format!("store get {key}"));
        None
    }

    fn put(&self, key: &str, _value: &[u8]) -> bool {
        self.seen.add(format!("store put {key}"));
        true
    }

    fn delete(&self, key: &str) {
        self.seen.add(format!("store delete {key}"));
    }

    fn keys(&self, prefix: &str) -> Vec<String> {
        self.seen.add(format!("store list {prefix}"));
        Vec::new()
    }
}

fn settings() -> Settings {
    Settings {
        server: String::from(SERVER),
        data_dir: std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")),
        storage_bytes: 1_000_000,
    }
}

fn host(network: Box<dyn Network>, seen: &Seen, writes: bool) -> Host {
    let ports = Ports {
        network,
        secrets: Box::new(Keys {
            seen: seen.clone(),
            writes,
        }),
        store: Box::new(Files { seen: seen.clone() }),
        player: Box::new(NoPlayer),
    };
    Host::with_ports(&settings(), ports).expect("a host opens")
}

fn scripted(lines: Vec<(&'static str, u32, Vec<u8>)>, seen: &Seen) -> Box<dyn Network> {
    Box::new(Scripted {
        seen: seen.clone(),
        wrote: Wrote::default(),
        lines,
    })
}

#[test]
fn a_run_begins_with_the_layers_own_files_then_what_was_kept_then_hello() {
    let seen = Seen::default();
    let mut host = host(scripted(Vec::new(), &seen), &seen, true);
    host.step(Vec::new());
    let all = seen.all();
    // Workspace builds unify `offline/saved` from `bridge-c`, which reads `saved.pb` first.
    let rest = all
        .strip_prefix(&[String::from("store get saved.pb")])
        .unwrap_or(&all);
    assert_eq!(
        rest[..6],
        [
            // The layer loads before the core runs at all: its waiting commands, then its index.
            "store list qp/",
            "store get index.pb",
            // Then the core reads what it kept, and only then does it reach a server.
            "secret get device",
            "secret get session.pb",
            "net /v1/hello",
            "secret put device",
        ]
    );
}

#[test]
fn a_turn_hands_a_surface_the_views_and_the_targets_the_core_opened() {
    let seen = Seen::default();
    let mut host = host(scripted(Vec::new(), &seen), &seen, true);
    let first = host.step(Vec::new());
    // While /v1/hello is still in flight, Core holds Wait instead of flashing Door.
    assert_eq!(
        first
            .opens
            .iter()
            .map(|open| open.target)
            .collect::<Vec<_>>(),
        [Target::Wait]
    );
    // Once the unreachable /v1/hello finishes, an unreachable server counts as accounts required,
    // so Core moves to the start screen.
    let mut turns = vec![first];
    for _ in 0..20 {
        let turn = host.drain();
        let saw_start = turn.opens.iter().any(|open| open.target == Target::Start);
        turns.push(turn);
        if saw_start {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let opens: Vec<_> = turns
        .iter()
        .flat_map(|turn| turn.opens.iter().map(|open| open.target))
        .collect();
    assert_eq!(opens, [Target::Wait, Target::Start]);
    assert!(
        turns.iter().flat_map(|t| t.views.iter()).any(|view| view
            .route
            .as_ref()
            .is_some_and(|route| route.target == Target::Start)),
        "no view carried the start route: {turns:?}",
    );
    assert!(turns.iter().all(|turn| turn.pages.is_empty()));
    assert!(turns.iter().all(|turn| turn.notices.is_empty()));
}

#[test]
fn a_request_a_surface_prepared_comes_back_under_the_id_it_gave() {
    let seen = Seen::default();
    let mut host = host(
        scripted(vec![("/v1/screens/home", 200, PAGE.to_vec())], &seen),
        &seen,
        true,
    );
    host.step(Vec::new());
    host.drain();
    host.step(vec![Event {
        id: Some(String::from("ask-1")),
        body: EventBody::Action {
            action: Action::Request {
                method: HttpMethod::Get,
                path: String::from("/v1/screens/home"),
                body: None,
            },
        },
    }]);
    let turn = host.drain();
    let mine: Vec<_> = turn
        .replies
        .iter()
        .filter(|reply| reply.request == "ask-1")
        .collect();
    assert_eq!(mine.len(), 1, "replies were {:?}", turn.replies);
    assert_eq!(mine[0].status, 200);
    assert_eq!(
        mine[0].body, PAGE,
        "the answer reaches whoever asked, byte for byte"
    );
    assert!(seen.all().contains(&String::from("net /v1/screens/home")));
}

#[test]
fn a_request_that_got_no_answer_is_told_to_whoever_asked_as_status_0() {
    let seen = Seen::default();
    let mut host = host(Box::new(Silent), &seen, true);
    host.step(Vec::new());
    host.drain();
    host.step(vec![Event {
        id: Some(String::from("ask-7")),
        body: EventBody::Action {
            action: Action::Request {
                method: HttpMethod::Get,
                path: String::from("/v1/screens/home"),
                body: None,
            },
        },
    }]);
    let turn = host.drain();
    let mine: Vec<_> = turn
        .replies
        .iter()
        .filter(|reply| reply.request == "ask-7")
        .collect();
    assert_eq!(mine.len(), 1, "replies were {:?}", turn.replies);
    assert_eq!(mine[0].status, 0);
    assert!(mine[0].body.is_empty());
}

/// A sign in answer the core accepts, so the next thing it does is keep the session.
const SIGNED_IN: &str = r#"{"user_id":"u1","email":"someone@example.test","access_token":"aaaaaaaaaaaaaaaaaaaaaaaa","refresh_token":"rrrrrrrrrrrrrrrrrrrrrrrr","expires_in":900}"#;

/// The sign in answer as the host's wire carries it (decision 82: protobuf).
fn signed_in() -> Vec<u8> {
    let value: SignedIn = serde_json::from_str(SIGNED_IN).expect("a sign in answer");
    WIRE.write(&value).expect("written").0
}

/// Bytes a surface asked for and the host only passes on, so they need be no message at all.
const PAGE: &[u8] = b"a page the host hands on unread";

fn signs_in(host: &mut Host) {
    host.step(Vec::new());
    host.drain();
    host.step(vec![Event {
        id: None,
        body: EventBody::Action {
            action: Action::SignIn {
                email: String::from("someone@example.test"),
                password: String::from("a password"),
            },
        },
    }]);
    host.drain();
}

#[test]
fn a_secret_store_that_takes_writes_is_handed_the_session_to_keep() {
    let seen = Seen::default();
    let mut host = host(
        scripted(vec![("/v1/auth/password", 200, signed_in())], &seen),
        &seen,
        true,
    );
    signs_in(&mut host);
    assert!(
        seen.all().contains(&String::from("secret put session.pb")),
        "the session was never kept: {:?}",
        seen.all()
    );
}

#[test]
fn a_refused_write_is_answered_unsupported_and_the_core_asks_that_port_no_more() {
    let seen = Seen::default();
    // This store refuses the device key, the first thing the core writes. On an answer of
    // `Unsupported` the core stops using the port and holds its tokens in memory, so a session
    // that signs in after it is never offered to the store at all.
    let mut host = host(
        scripted(vec![("/v1/auth/password", 200, signed_in())], &seen),
        &seen,
        false,
    );
    signs_in(&mut host);
    let lines = seen.all();
    assert!(lines.contains(&String::from("secret put device")));
    assert!(
        !lines.contains(&String::from("secret put session")),
        "a refused store was asked again: {lines:?}"
    );
}

#[test]
fn an_unanswerable_server_leaves_a_wake_for_the_surface_to_honour() {
    let seen = Seen::default();
    let mut host = host(scripted(Vec::new(), &seen), &seen, true);
    // The first turn sends hello; the 503 arrives on the next drain and the core backs off.
    host.step(Vec::new());
    let turn = host.drain();
    // A `Duration`, not an instant: the clock the core names its wake on is this host's own and
    // nothing public reads it, so a surface could not turn an instant into a wait.
    let wake = turn
        .wake_in
        .expect("no wake came back, so nothing would ever ask again");
    assert!(
        wake <= Duration::from_secs(60),
        "a wake no surface would sit through: {wake:?}"
    );
}

/// A 401 is kept from a surface only when the request carried a token, and the host decides that
/// by looking for one header name (`src/host.rs`). The name is not this crate's: the core writes
/// it in one place, `platform/core/src/net.rs`, and nothing here can stop it changing. The unit
/// test of that rule hands the decision in as a `bool` of its own choosing, so it would still
/// pass the day the core stopped sending the header. This one reads the header off the request
/// the core really made.
///
/// Both assertions are here because they fail for different changes. Drop the header or rename it
/// and the first fails. Re-case it to `authorization` and the first still holds while the second
/// fails, because the host's own match is exact. Either way a signed in viewer is shown a refusal
/// the core was about to refresh away, which is the whole defect this guards.
///
/// Both were made to fail on purpose on 2026-11-12, from this side, because `platform/core` is
/// not this package's to edit. Asked for a name the core does not send, the first went red on the
/// names it had really recorded: `["Api-Version", "Authorization", "Client-App", "Client-Class",
/// "Client-Os", "Client-Version"]`. With the sign in taken out, which is the world where the core
/// writes no bearer header, the second went red by itself and printed what a viewer would have
/// been shown: `Reply { request: "ask-401", status: 401, body: "{\"code\":\"token_expired\"}" }`.
/// Not demonstrated: a core that really sends the name in another case, which needs an edit to
/// the core. That middle case is reasoned from the host's exact match and no further.
///
/// The turn examined is the one the first answer arrived in. What a later refresh does with the
/// same id is the core's own rule, and `platform/kit/core`'s to prove.
#[test]
fn the_401_a_surface_never_sees_is_decided_by_the_header_the_core_really_wrote() {
    let seen = Seen::default();
    let wrote = Wrote::default();
    let mut host = host(
        Box::new(Scripted {
            seen: seen.clone(),
            wrote: wrote.clone(),
            lines: vec![
                ("/v1/auth/password", 200, signed_in()),
                // The answer a token that was just accepted should never get, and the one the
                // core answers by refreshing rather than by giving up.
                ("/v1/screens/home", 401, b"token expired".to_vec()),
            ],
        }),
        &seen,
        true,
    );
    signs_in(&mut host);
    let before = wrote.count();
    host.step(vec![Event {
        id: Some(String::from("ask-401")),
        body: EventBody::Action {
            action: Action::Request {
                method: HttpMethod::Get,
                path: String::from("/v1/screens/home"),
                body: None,
            },
        },
    }]);
    let turn = host.drain();

    let names: Vec<String> = wrote
        .since(before)
        .into_iter()
        .filter(|wire| wire.path == "/v1/screens/home")
        .flat_map(|wire| wire.names)
        .collect();
    assert!(
        !names.is_empty(),
        "the core made no request to that path, so nothing was proved either way"
    );
    assert!(
        names
            .iter()
            .any(|name| name.eq_ignore_ascii_case("authorization")),
        "the core wrote no bearer header on a request made while signed in: {names:?}"
    );
    assert!(
        !turn.replies.iter().any(|reply| reply.request == "ask-401"),
        "a signed in viewer was shown a 401 the core was about to refresh away: {:?}",
        turn.replies
    );
}

fn compact_stateful_wasm() -> Vec<u8> {
    fn sec(id: u8, payload: &[u8], out: &mut Vec<u8>) {
        out.push(id);
        out.push(u8::try_from(payload.len()).unwrap());
        out.extend_from_slice(payload);
    }

    let mut wasm = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
    sec(
        1,
        &[
            3, 0x60, 0, 1, 0x7F, 0x60, 1, 0x7E, 0, 0x60, 2, 0x7E, 0x7F, 0,
        ],
        &mut wasm,
    );
    sec(3, &[4, 0, 1, 2, 0], &mut wasm);
    sec(5, &[1, 0x00, 4], &mut wasm);
    let mut exports = vec![5];
    for (name, kind, idx) in [
        ("memory", 0x02u8, 0u8),
        ("game_abi", 0x00, 0),
        ("game_init", 0x00, 1),
        ("game_frame", 0x00, 2),
        ("game_screen", 0x00, 3),
    ] {
        exports.push(u8::try_from(name.len()).unwrap());
        exports.extend_from_slice(name.as_bytes());
        exports.push(kind);
        exports.push(idx);
    }
    sec(7, &exports, &mut wasm);

    let f0: &[u8] = &[0, 0x41, 1, 0x0B];
    let f1: &[u8] = &[0, 0x41, 0x80, 0x88, 0x0E, 0x20, 0, 0xA7, 0x36, 2, 0, 0x0B];
    let f2: &[u8] = &[
        0, 0x41, 0x80, 0x88, 0x0E, 0x41, 0x80, 0x88, 0x0E, 0x28, 2, 0, 0x20, 1, 0x6A, 0x41, 1,
        0x6A, 0x36, 2, 0, 0x41, 0, 0x41, 0x80, 0x88, 0x0E, 0x28, 2, 0, 0x36, 2, 0, 0x0B,
    ];
    let f3: &[u8] = &[0, 0x41, 0, 0x0B];
    let mut code = vec![4];
    for f in [f0, f1, f2, f3] {
        code.push(u8::try_from(f.len()).unwrap());
        code.extend_from_slice(f);
    }
    sec(10, &code, &mut wasm);
    wasm
}

#[test]
fn desktop_games_runner_launches_from_games_screen_steps_input_and_persists_save_state() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("desktop-games-e2e");
    let _ = std::fs::remove_dir_all(&dir);
    let store = FileStore::new(&dir);

    let games_json = r#"{
        "name":"games",
        "ttl_s":30,
        "sections":[
            {"id":"game.paddle","kind":"notice","notice":{"label":"games.paddle","text":"Paddle","action_label":"Play","action_address":"/games/paddle"}},
            {"id":"game.plasma","kind":"notice","notice":{"label":"games.plasma","text":"Plasma","action_label":"Play","action_address":"/games/plasma"}},
            {"id":"game.breakwater","kind":"notice","notice":{"label":"games.breakwater","text":"Signal at Breakwater Point","action_label":"Play","action_address":"/games/breakwater"}}
        ]
    }"#;
    let screen: Screen = serde_json::from_str(games_json).expect("valid games screen json");
    let listed = DesktopGamesRunner::games_on_screen(&screen);
    assert_eq!(
        listed,
        vec![
            BuiltinGame::Paddle,
            BuiltinGame::Plasma,
            BuiltinGame::Breakwater
        ]
    );

    // Render screen through Surface and press Play on the first notice card (`Paddle`).
    let mut surface = Surface::new();
    let mut turn = Turn::default();
    turn.views.push(contract::core_msg::View {
        route: Some(contract::core_msg::RouteTarget {
            target: Target::Screen,
            title: None,
            episode: None,
            screen: None,
            genre: None,
            next: None,
            code: None,
        }),
        ..Default::default()
    });
    turn.pages.push(contract::core_msg::ScreenBody {
        request: String::from("games"),
        body: core_rules::Wire::Proto
            .write(
                &serde_json::from_str::<contract::screen::Screen>(games_json)
                    .expect("games screen"),
            )
            .expect("encode games screen"),
        stale: false,
    });
    surface.apply(&turn);
    let win = Window::new(1280.0, 800.0);
    let scene = surface.draw(win);
    let play_rect = scene
        .parts
        .iter()
        .find(|p| p.touch.is_some() && p.says.contains("Play"))
        .expect("Play button for Paddle")
        .rect;
    let asks = surface.click(win, play_rect.x + 1.0, play_rect.y + 1.0);
    assert_eq!(asks, vec![Ask::Go(String::from("/games/paddle"))]);

    // Launch real `wasmi` game session (`paddle`) from the surface navigation Ask & step keyboard input.
    let mut paddle = DesktopGamesRunner::launch_from_ask(&asks[0], "profile-1", 42)
        .expect("launch succeeds")
        .expect("games route launches session");
    assert_eq!(paddle.game(), BuiltinGame::Paddle);
    let initial_digest = paddle.screen_digest();
    for i in 0..30u64 {
        let keys = if i % 2 == 0 {
            &[GameKey::Up][..]
        } else {
            &[GameKey::Down][..]
        };
        let frame = paddle.step_keys((i + 1) * 16, keys).unwrap();
        assert_eq!(frame.len(), 320 * 180 * 4);
    }
    assert_ne!(paddle.screen_digest(), initial_digest);
    assert!(paddle.last_frame_fuel() > 0);

    // Plasma also loads and steps cleanly in `wasmi` under fuel cap.
    let mut plasma = DesktopGamesRunner::launch("/games/plasma", "profile-1", 7).unwrap();
    let frame = plasma.step_keys(16, &[GameKey::Ok]).unwrap();
    assert_eq!(frame.len(), 320 * 180 * 4);
    assert!(plasma.last_frame_fuel() > 0);

    // Signal at Breakwater Point loads, steps into gameplay, validates fuel budget, and supports
    // compact SaveStateSnapshot export -> FileStore -> import -> deterministic resume.
    let mut breakwater =
        DesktopGamesRunner::launch("/games/breakwater", "profile-1", 2026).unwrap();
    assert_eq!(breakwater.game(), BuiltinGame::Breakwater);
    let bw_title = breakwater.screen_digest();
    let bw_frame = breakwater.step_keys(16, &[GameKey::Ok]).unwrap();
    assert_eq!(bw_frame.len(), 320 * 180 * 4);
    assert!(breakwater.last_frame_fuel() > 0);
    assert!(breakwater.last_frame_fuel() < 10_000_000);
    let _ = breakwater.step_keys(32, &[]).unwrap();
    let _ = breakwater.step_keys(48, &[GameKey::Ok]).unwrap();
    assert_ne!(breakwater.screen_digest(), bw_title);

    let bw_snap = breakwater
        .export_snapshot()
        .expect("breakwater compact save export");
    DesktopGamesRunner::save_to_store(&store, &bw_snap).expect("save breakwater snapshot");
    let bw_loaded =
        DesktopGamesRunner::load_from_store(&store, "profile-1", BuiltinGame::Breakwater)
            .expect("load breakwater snapshot")
            .expect("breakwater snapshot exists");
    let mut bw_resumed = DesktopGamesRunner::launch("/games/breakwater", "profile-1", 0).unwrap();
    bw_resumed
        .import_snapshot(&bw_loaded)
        .expect("import breakwater snapshot");
    for step in 0..8u64 {
        let keys = if step < 4 { &[GameKey::Right][..] } else { &[] };
        let ms = 64 + step * 16;
        breakwater.step_keys(ms, keys).unwrap();
        bw_resumed.step_keys(ms, keys).unwrap();
    }
    assert_eq!(breakwater.screen_digest(), bw_resumed.screen_digest());

    // SaveStateSnapshot export -> FileStore persistence -> SHA-256 verification -> exact restore
    // on a compact (<= 256 KiB) Wasm game instance.
    let compact = compact_stateful_wasm();
    let mut continuous =
        DesktopGamesRunner::launch_wasm(BuiltinGame::Paddle, &compact, "profile-1", 99).unwrap();
    let mut split =
        DesktopGamesRunner::launch_wasm(BuiltinGame::Paddle, &compact, "profile-1", 99).unwrap();
    for i in 0..10u64 {
        continuous
            .step_keys((i + 1) * 16, &[GameKey::Right])
            .unwrap();
        split.step_keys((i + 1) * 16, &[GameKey::Right]).unwrap();
    }
    let snapshot = split.export_snapshot().expect("export compact save state");
    DesktopGamesRunner::save_to_store(&store, &snapshot).expect("save snapshot to FileStore");

    let loaded = DesktopGamesRunner::load_from_store(&store, "profile-1", BuiltinGame::Paddle)
        .expect("load snapshot")
        .expect("snapshot exists");
    let mut resumed =
        DesktopGamesRunner::launch_wasm(BuiltinGame::Paddle, &compact, "profile-1", 0).unwrap();
    resumed
        .import_snapshot(&loaded)
        .expect("import saved snapshot");
    for i in 10..20u64 {
        continuous.step_keys((i + 1) * 16, &[GameKey::Up]).unwrap();
        resumed.step_keys((i + 1) * 16, &[GameKey::Up]).unwrap();
    }
    assert_eq!(continuous.screen_digest(), resumed.screen_digest());

    // Other profile cannot read profile-1's save state.
    assert!(
        DesktopGamesRunner::load_from_store(&store, "profile-2", BuiltinGame::Paddle)
            .unwrap()
            .is_none()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn player_listen_wires_driver_events_into_host_inbox() {
    use contract::driver::{DriverCommand, DriverEvent};
    use desktop::{DriverReport, Player};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    struct ReportingPlayer {
        report: Arc<Mutex<Option<DriverReport>>>,
    }
    impl Player for ReportingPlayer {
        fn command(&mut self, given: DriverCommand) {
            if let DriverCommand::Open { generation, .. } = given
                && let Some(report) = self.report.lock().expect("lock").as_ref()
            {
                report(generation, DriverEvent::FirstFrame);
            }
        }
        fn listen(&mut self, report: DriverReport) {
            *self.report.lock().expect("lock") = Some(report);
        }
    }

    let dir = std::env::temp_dir().join(format!("desktop-driver-listen-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let report_slot = Arc::new(Mutex::new(None));
    let settings = desktop::Settings {
        server: "http://127.0.0.1:1".to_owned(),
        data_dir: dir.clone(),
        storage_bytes: 1024,
    };
    let mut host = desktop::Host::with_ports(
        &settings,
        desktop::Ports {
            network: Box::new(
                desktop::HttpNetwork::new(tokio::runtime::Runtime::new().unwrap().handle().clone())
                    .unwrap(),
            ),
            secrets: Box::new(desktop::FileSecrets::new(dir.join("s"))),
            store: Box::new(desktop::FileStore::new(dir.join("st"))),
            player: Box::new(ReportingPlayer {
                report: Arc::clone(&report_slot),
            }),
        },
    )
    .expect("host opens");
    assert!(
        report_slot.lock().expect("lock").is_some(),
        "Host must call Player::listen"
    );
    let turn = host.driver(1, DriverEvent::FirstFrame);
    let _ = host.wait(Duration::from_millis(10));
    let _ = turn;
    let _ = std::fs::remove_dir_all(&dir);
}

/// Requests that wait for the test to answer them.
#[derive(Clone, Default)]
struct Waiting(Arc<Mutex<Vec<(String, Done)>>>);

impl Network for Waiting {
    fn send(&self, call: Call, done: Done) {
        let path = call.url.replace(SERVER, "");
        self.0.lock().expect("the list").push((path, done));
    }

    fn watch(&self, _changed: Box<dyn Fn(bool) + Send + Sync + 'static>) {}
}

impl Waiting {
    fn answer(&self, path: &str, body: Vec<u8>) {
        let mut waits = self.0.lock().expect("the list");
        let at = waits.iter().position(|(asked, _)| asked == path);
        let (_, done) = waits.remove(at.unwrap_or_else(|| panic!("{path} was not asked")));
        drop(waits);
        done(Answer::Reply {
            status: 200,
            etag: None,
            body,
        });
    }
}

/// A title read in one profile and answered in the next says what the first one may see.
#[test]
fn a_read_made_in_the_profile_that_was_left_is_told_to_nobody() {
    let seen = Seen::default();
    let network = Waiting::default();
    let mut host = host(Box::new(network.clone()), &seen, true);
    host.step(Vec::new());
    let act = |action| Event {
        id: None,
        body: EventBody::Action { action },
    };
    host.step(vec![act(Action::SignIn {
        email: String::from("someone@example.test"),
        password: String::from("a password"),
    })]);
    network.answer("/v1/auth/password", signed_in());
    host.drain();
    let ask = |id: &str, path: &str| Event {
        id: Some(id.to_owned()),
        body: EventBody::Action {
            action: Action::Request {
                method: HttpMethod::Get,
                path: path.to_owned(),
                body: None,
            },
        },
    };
    let (title, account) = ("/v1/titles/movie/7", "/v1/devices");
    for (profile, late) in [("p1", false), ("p2", true)] {
        let id = format!("title-{profile}");
        // Asked in the profile before, and answered only after this one is in use.
        host.step(vec![act(Action::EnterProfile {
            profile: profile.to_owned(),
            pin: None,
        })]);
        if late {
            host.step(vec![ask("late", title), ask("mine", account)]);
        }
        let entered = format!(
            r#"{{"profile":{{"id":"{profile}","name":"A","kids":false,"main":true,
            "has_pin":false}},"home":"home"}}"#
        );
        let entered: contract::account::ProfileEntered =
            serde_json::from_str(&entered).expect("an entry");
        let entered = WIRE.write(&entered).expect("written").0;
        network.answer(&format!("/v1/profiles/{profile}/enter"), entered);
        if late {
            network.answer(title, PAGE.to_vec());
            network.answer(account, PAGE.to_vec());
        }
        // The switch and the late answers may come in one turn.
        let turn = host.drain();
        let said = |id: &str| {
            let of = turn.replies.iter().find(|reply| reply.request == id);
            of.map(|reply| (reply.status, reply.body.clone()))
        };
        if late {
            assert_eq!(said("late"), Some((0, Vec::new())), "shown to {profile}");
            assert_eq!(said("mine"), Some((200, PAGE.to_vec())), "of the account");
        }
        host.step(vec![ask(&id, title)]);
        network.answer(title, PAGE.to_vec());
        let turn = host.drain();
        let mine = turn.replies.iter().find(|reply| reply.request == id);
        assert_eq!(mine.map(|reply| reply.status), Some(200), "its own read");
    }
}

fn let_in(profile: &str) -> Vec<u8> {
    let entered = format!(
        r#"{{"profile":{{"id":"{profile}","name":"A","kids":false,"main":true,
        "has_pin":false}},"home":"home"}}"#
    );
    let entered: contract::account::ProfileEntered =
        serde_json::from_str(&entered).expect("an entry");
    WIRE.write(&entered).expect("written").0
}

/// The page of one profile and the answer that lets the next one in wait in the inbox together. A
/// surface takes every view before every page, so a page left in would be drawn after the switch.
#[test]
fn a_page_that_comes_with_the_switch_is_not_handed_on() {
    let seen = Seen::default();
    let network = Waiting::default();
    let mut host = host(Box::new(network.clone()), &seen, true);
    host.step(Vec::new());
    let act = |action| Event {
        id: None,
        body: EventBody::Action { action },
    };
    let enter = |profile: &str| {
        act(Action::EnterProfile {
            profile: profile.to_owned(),
            pin: None,
        })
    };
    host.step(vec![act(Action::SignIn {
        email: String::from("someone@example.test"),
        password: String::from("a password"),
    })]);
    network.answer("/v1/auth/password", signed_in());
    host.drain();
    host.step(vec![enter("p1")]);
    network.answer("/v1/profiles/p1/enter", let_in("p1"));
    host.drain();

    for page_first in [true, false] {
        host.step(vec![enter("p2")]);
        let switch = || network.answer("/v1/profiles/p2/enter", let_in("p2"));
        let page = || network.answer("/v1/screens/home", PAGE.to_vec());
        if page_first {
            page();
            switch();
        } else {
            switch();
            page();
        }
        let turn = host.drain();
        let last = turn
            .views
            .iter()
            .rev()
            .find_map(|view| view.session.as_ref());
        assert_eq!(
            last.and_then(|session| session.profile.as_deref()),
            Some("p2")
        );
        assert!(turn.pages.is_empty(), "page first: {page_first}");
        // Its own page is handed on, and back in the first profile the next round begins.
        network.answer("/v1/screens/home", PAGE.to_vec());
        assert_eq!(host.drain().pages.len(), 1);
        host.step(vec![enter("p1")]);
        network.answer("/v1/profiles/p1/enter", let_in("p1"));
        host.drain();
    }
}
