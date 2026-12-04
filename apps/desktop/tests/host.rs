//! The host, with the ports filled by this test. What is proved here is the wiring: which port is
//! asked in which order, and what one turn hands a surface. The core's own rules are proved
//! against the core in `platform/kit/core`, not again here.

use contract::account::SignedIn;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use contract::core_msg::{Action, Event, EventBody, HttpMethod, Target};
use desktop::{Answer, Call, Done, Host, Network, NoPlayer, Ports, Secrets, Settings, Store, WIRE};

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
    assert_eq!(
        seen.all()[..8],
        [
            // The layer loads before the core runs at all: its waiting commands, then its index,
            // under this host's protobuf names, then what a JSON build kept, which is read once
            // (decision 82, D1b).
            "store list qp/",
            "store get index.pb",
            "store list q/",
            "store get index",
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
    let turn = host.step(Vec::new());
    // An unreachable server counts as accounts required, so a visitor is sent to the start screen.
    assert_eq!(
        turn.opens
            .iter()
            .map(|open| open.target)
            .collect::<Vec<_>>(),
        [Target::Wait, Target::Start]
    );
    assert!(
        turn.views.iter().any(|view| view
            .route
            .as_ref()
            .is_some_and(|route| route.target == Target::Start)),
        "no view carried the start route: {:?}",
        turn.views
    );
    assert!(turn.pages.is_empty());
    assert!(turn.notices.is_empty());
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
