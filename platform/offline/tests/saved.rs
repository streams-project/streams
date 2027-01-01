//! The titles kept on a device, driven through the real core inside the layer: what a viewer
//! asks, what the server answers and what the host reports, each as the host would send it.

use std::collections::BTreeMap;

use contract::Body;
use contract::core_msg::{
    Action, CoreConfig, CoreIn, CoreInTag, CoreOut, DownloadCard, DownloadOp, DownloadState,
    DownloadsView, Effect, EffectBody, Event, EventBody, NoAnswerReason, SecretOp, StoreOp,
    TransferFile, TransferOp, TransferState,
};
use contract::error::{ErrorBody, ErrorCode};
use contract::kept::{KeptDownloads, KeptSession};
use contract::play::{DownloadAsk, DownloadGrant};
use contract::version::WIRE_VERSION;
use contract::{EpisodeRef, TitleKey};
use core_rules::{Step, Wire};
use offline::Machine;
use offline::saved::key_of;
use serde_json::json;

const NOW: u64 = 1_793_836_800_000;
const DAY: u64 = 86_400_000;
const SCOPE: &str = "u1/p1";

/// What the server answers to a request for a grant.
type Server = Box<dyn Fn(&DownloadAsk) -> (u32, Option<Body>)>;

/// A phone: a store, a secret, a server that answers what the test says, and a port that only
/// writes down what it was told.
struct Phone {
    machine: Machine,
    mono: u64,
    store: BTreeMap<String, Body>,
    session: Option<Body>,
    online: bool,
    grant: Server,
    asked: Vec<DownloadAsk>,
    told: Vec<(TransferOp, String, Option<TransferFile>)>,
    view: Option<DownloadsView>,
    signed_in: bool,
    only: bool,
    paths: Vec<String>,
}

fn film(n: u32) -> TitleKey {
    TitleKey::parse(&format!("movie:{n}")).unwrap()
}

fn grant(title: TitleKey, episode: Option<EpisodeRef>, sha: char, end: u64) -> DownloadGrant {
    DownloadGrant {
        title,
        episode,
        profile_id: "p1".into(),
        url: "https://media.example/file.mp4".into(),
        total_bytes: 900,
        sha256: sha.to_string().repeat(64),
        expires_at_ms: end,
    }
}

fn error(status: u32, code: ErrorCode) -> (u32, Option<Body>) {
    let body = ErrorBody {
        code,
        label: "error.test".into(),
        build: "b".into(),
        retry_after_s: None,
        notice: None,
    };
    (status, Wire::Proto.write(&body))
}

fn session() -> Body {
    Wire::Proto
        .write(&KeptSession {
            refresh_token: "rt".into(),
            user_id: "u1".into(),
            email: "a@b.example".into(),
            profile: Some("p1".into()),
            kids: false,
            seen_ms: None,
        })
        .unwrap()
}

fn machine(downloads_only: bool) -> Machine {
    let config: CoreConfig = serde_json::from_value(json!({
        "contract": WIRE_VERSION, "type": "core_config", "class": "phone", "form": "phone",
        "mode": "local", "app": "sample", "version": "1.0.0", "os": "sample-os",
        "seed": "00112233445566778899aabbccddeeff",
        "layer": {"boot_id": "boot-1", "storage_bytes": 1_000_000,
                  "downloads_only": downloads_only},
    }))
    .unwrap();
    Machine::open(config).unwrap()
}

impl Phone {
    fn new(online: bool) -> Self {
        Self {
            machine: machine(false),
            mono: 1_000,
            store: BTreeMap::new(),
            session: Some(session()),
            online,
            grant: Box::new(|ask| {
                let grant = grant(ask.title, ask.episode.clone(), 'a', NOW + DAY);
                (200, Wire::Proto.write(&grant))
            }),
            asked: Vec::new(),
            told: Vec::new(),
            view: None,
            signed_in: false,
            only: false,
            paths: Vec::new(),
        }
    }

    fn only_downloads(&mut self) {
        self.only = true;
        self.machine = machine(true);
    }

    fn started(online: bool) -> Self {
        let mut phone = Self::new(online);
        phone.send(Vec::new());
        phone
    }

    /// The app is closed and opened again: only the store and the secret remain.
    fn restart(&mut self) {
        self.machine = machine(self.only);
        self.view = None;
        self.asked.clear();
        self.told.clear();
        self.send(Vec::new());
    }

    /// Step, and answer every effect until the core is quiet.
    fn send(&mut self, events: Vec<Event>) {
        let mut events = events;
        for _ in 0..60 {
            self.mono += 1;
            let out = self.step(std::mem::take(&mut events));
            for effect in out.effects {
                events.extend(self.answer(effect));
            }
            if events.is_empty() {
                return;
            }
        }
        panic!("the core never went quiet");
    }

    fn step(&mut self, events: Vec<Event>) -> CoreOut {
        let out = self.machine.step(CoreIn {
            contract: serde_json::from_value(json!(WIRE_VERSION)).unwrap(),
            tag: CoreInTag::CoreIn,
            now_ms: NOW + self.mono,
            mono_ms: self.mono,
            events,
        });
        if let Some(view) = &out.view {
            if let Some(downloads) = &view.downloads {
                self.view = Some(downloads.clone());
            }
            if let Some(session) = &view.session {
                self.signed_in = session.scope.is_some();
            }
        }
        out
    }

    fn answer(&mut self, effect: Effect) -> Option<Event> {
        let body = match effect.body {
            EffectBody::Store { op, key, value } => {
                let key = key.unwrap_or_default();
                let mut found = None;
                let mut keys = Vec::new();
                match op {
                    StoreOp::Get => found = self.store.get(&key).cloned(),
                    StoreOp::Put => {
                        self.store.insert(key, value.unwrap());
                    }
                    StoreOp::Delete => {
                        self.store.remove(&key);
                    }
                    _ => {
                        keys = self
                            .store
                            .keys()
                            .filter(|k| k.starts_with(&key))
                            .cloned()
                            .collect()
                    }
                }
                EventBody::StoreDone { value: found, keys }
            }
            EffectBody::Secret { op, name, value } => {
                let mut found = None;
                if name == "session.pb" {
                    match op {
                        SecretOp::Get => found.clone_from(&self.session),
                        SecretOp::Put => self.session = value,
                        _ => self.session = None,
                    }
                }
                EventBody::SecretDone { value: found }
            }
            EffectBody::Http { path, body, .. } => {
                self.paths.push(path.clone());
                if !self.online {
                    EventBody::HttpFailed {
                        reason: NoAnswerReason::Offline,
                    }
                } else if path == "/v1/downloads" {
                    let ask: DownloadAsk = Wire::Proto.read(body.unwrap().as_bytes()).unwrap();
                    let (status, body) = (self.grant)(&ask);
                    self.asked.push(ask);
                    EventBody::HttpDone {
                        status,
                        headers: BTreeMap::new(),
                        body,
                    }
                } else if path == "/v1/auth/refresh" {
                    EventBody::HttpDone {
                        status: 200,
                        headers: BTreeMap::new(),
                        body: Wire::Proto.write(&contract::account::SignedIn {
                            access_token: "at".into(),
                            refresh_token: "rt2".into(),
                            expires_in: 100_000,
                            user_id: "u1".into(),
                            email: "a@b.example".into(),
                        }),
                    }
                } else {
                    return None;
                }
            }
            EffectBody::Transfer { op, key, file } => {
                self.told.push((op, key, file));
                return None;
            }
            _ => return None,
        };
        Some(Event {
            id: Some(effect.id),
            body,
        })
    }

    fn act(&mut self, action: Action) {
        self.send(vec![Event {
            id: None,
            body: EventBody::Action { action },
        }]);
    }

    fn ask(&mut self, op: DownloadOp, title: TitleKey) {
        self.act(Action::Download {
            op,
            title,
            episode: None,
            card: Some(DownloadCard {
                name: "A film".into(),
                episode_name: None,
                image: None,
                runtime_min: None,
            }),
        });
    }

    fn report(&mut self, title: TitleKey, state: TransferState, bytes: Option<u64>) {
        self.send(vec![Event {
            id: None,
            body: EventBody::Transfer {
                key: key_of(SCOPE, title, None),
                state,
                bytes,
            },
        }]);
    }

    fn network(&mut self, online: bool) {
        self.online = online;
        self.send(vec![Event {
            id: None,
            body: EventBody::Network { online },
        }]);
    }

    fn states(&self) -> Vec<DownloadState> {
        let items = &self.view.as_ref().expect("a list").items;
        items.iter().map(|item| item.state).collect()
    }

    fn kept(&self) -> KeptDownloads {
        let body = self.store.get("saved.pb").expect("a kept list");
        Wire::Proto.read(body.as_bytes()).unwrap()
    }

    fn ops(&self) -> Vec<TransferOp> {
        self.told.iter().map(|(op, ..)| *op).collect()
    }
}

#[test]
fn n18_a_film_is_asked_for_moved_and_kept_with_the_sizes_the_server_and_the_host_gave() {
    let mut phone = Phone::started(true);
    assert_eq!(phone.states(), []);
    phone.ask(DownloadOp::Add, film(7));
    assert_eq!(phone.states(), [DownloadState::Queued]);
    let (op, key, file) = phone.told[0].clone();
    assert_eq!((op, key), (TransferOp::Start, key_of(SCOPE, film(7), None)));
    let file = file.unwrap();
    assert_eq!((file.total_bytes, file.wifi_only), (900, true));

    phone.report(film(7), TransferState::Running, Some(300));
    let item = phone.view.clone().unwrap().items.remove(0);
    assert_eq!((item.state, item.bytes), (DownloadState::Running, 300));
    assert_eq!(item.total_bytes, Some(900));
    phone.report(film(7), TransferState::Done, None);
    let item = phone.view.clone().unwrap().items.remove(0);
    assert_eq!((item.state, item.bytes), (DownloadState::Done, 900));
    assert_eq!(phone.kept().items[0].item.state, DownloadState::Done);
}

#[test]
fn with_no_connection_a_restart_still_shows_the_list_of_the_profile_that_was_in_use() {
    let mut phone = Phone::started(true);
    phone.ask(DownloadOp::Add, film(7));
    phone.report(film(7), TransferState::Done, None);
    phone.online = false;
    phone.restart();
    assert!(phone.signed_in, "the kept session has its profile");
    assert_eq!(phone.states(), [DownloadState::Done]);
    assert!(
        phone.told.is_empty(),
        "nothing is touched: {:?}",
        phone.told
    );
}

#[test]
fn asked_for_with_no_connection_it_waits_and_goes_when_the_network_is_back() {
    let mut phone = Phone::started(true);
    phone.network(false);
    phone.ask(DownloadOp::Add, film(7));
    assert_eq!(phone.states(), [DownloadState::WaitingConnection]);
    assert!(phone.told.is_empty());
    phone.network(true);
    assert_eq!(phone.states(), [DownloadState::Queued]);
    assert_eq!(phone.ops(), [TransferOp::Start]);
}

#[test]
fn once_one_file_moves_the_others_wait_for_their_turn_and_not_for_the_network() {
    let mut phone = Phone::started(true);
    for n in [7, 8, 9] {
        phone.ask(DownloadOp::Add, film(n));
    }
    phone.report(film(7), TransferState::WaitingWifi, None);
    phone.report(film(8), TransferState::WaitingConnection, None);
    phone.ask(DownloadOp::Pause, film(9));
    phone.report(film(7), TransferState::Running, Some(300));
    assert_eq!(
        phone.states(),
        [
            DownloadState::Running,
            DownloadState::Queued,
            DownloadState::Paused
        ]
    );
}

#[test]
fn pause_keeps_a_late_report_out_and_resume_asks_for_a_fresh_grant() {
    let mut phone = Phone::started(true);
    phone.ask(DownloadOp::Add, film(7));
    phone.ask(DownloadOp::Pause, film(7));
    phone.report(film(7), TransferState::Running, Some(300));
    assert_eq!(phone.states(), [DownloadState::Paused]);
    assert_eq!(phone.kept().items[0].item.state, DownloadState::Paused);
    phone.restart();
    assert_eq!(phone.states(), [DownloadState::Paused]);
    assert!(phone.asked.is_empty(), "a paused film asks for nothing");
    phone.ask(DownloadOp::Resume, film(7));
    assert_eq!(phone.asked.len(), 1);
    assert_eq!(phone.ops(), [TransferOp::Start]);
}

#[test]
fn a_removed_film_is_gone_from_the_list_the_store_and_the_device() {
    let mut phone = Phone::started(true);
    phone.ask(DownloadOp::Add, film(7));
    phone.ask(DownloadOp::Add, film(8));
    phone.ask(DownloadOp::Remove, film(7));
    assert_eq!(phone.view.clone().unwrap().items.len(), 1);
    assert_eq!(phone.kept().items.len(), 1);
    assert_eq!(phone.told.last().unwrap().0, TransferOp::Remove);
    // A file the host still holds from before is not one of ours any more.
    phone.told.clear();
    phone.report(film(7), TransferState::Done, None);
    assert_eq!(phone.ops(), [TransferOp::Remove]);
}

#[test]
fn a_title_that_may_not_be_kept_fails_and_a_server_in_trouble_only_waits() {
    let mut phone = Phone::started(true);
    phone.grant = Box::new(|_| error(404, ErrorCode::NoSource));
    phone.ask(DownloadOp::Add, film(7));
    assert_eq!(phone.states(), [DownloadState::Failed]);
    phone.grant = Box::new(|_| error(503, ErrorCode::Unsupported));
    phone.ask(DownloadOp::Add, film(8));
    assert_eq!(
        phone.states(),
        [DownloadState::Failed, DownloadState::WaitingConnection]
    );
    assert!(phone.told.is_empty());
}

#[test]
fn a_grant_that_ran_out_on_the_way_is_asked_for_again_twice_and_no_more() {
    let mut phone = Phone::started(true);
    phone.ask(DownloadOp::Add, film(7));
    for asked in [2, 3] {
        phone.report(film(7), TransferState::Stale, None);
        assert_eq!(phone.asked.len(), asked);
        assert_eq!(phone.states(), [DownloadState::Queued]);
    }
    phone.report(film(7), TransferState::Stale, None);
    assert_eq!(phone.asked.len(), 3);
    assert_eq!(phone.states(), [DownloadState::Failed]);
}

#[test]
fn a_finished_film_is_asked_about_once_a_session_and_goes_only_when_the_server_refuses_it() {
    let mut phone = Phone::started(true);
    phone.ask(DownloadOp::Add, film(7));
    phone.report(film(7), TransferState::Done, None);

    // The same end date: the host has nothing to do.
    phone.restart();
    assert_eq!(phone.asked.len(), 1);
    assert!(phone.told.is_empty());
    phone.network(true);
    assert_eq!(phone.asked.len(), 1, "once in a session");

    // A server in trouble, or switched off, takes nothing away.
    for (status, code) in [(500, ErrorCode::Internal), (503, ErrorCode::Unsupported)] {
        phone.grant = Box::new(move |_| error(status, code));
        phone.restart();
        assert_eq!(phone.states(), [DownloadState::Done]);
        assert!(phone.told.is_empty());
    }

    // A later end date reaches the host with the file it is for.
    phone.grant = Box::new(|ask| {
        let grant = grant(ask.title, None, 'a', NOW + 2 * DAY);
        (200, Wire::Proto.write(&grant))
    });
    phone.restart();
    assert_eq!(phone.ops(), [TransferOp::Start]);
    assert_eq!(phone.states(), [DownloadState::Done]);

    // Other bytes under the same title do not replace a film nobody asked to fetch again.
    phone.grant = Box::new(|ask| {
        let grant = grant(ask.title, None, 'b', NOW + 9 * DAY);
        (200, Wire::Proto.write(&grant))
    });
    phone.restart();
    assert!(phone.told.is_empty());

    // The rules changed, or the licence ended.
    phone.grant = Box::new(|_| error(403, ErrorCode::Refused));
    phone.restart();
    assert_eq!(phone.states(), [DownloadState::Expired]);
    assert_eq!(phone.ops(), [TransferOp::Remove]);
    phone.restart();
    assert!(phone.asked.is_empty(), "there is no file left to ask about");
}

#[test]
fn past_its_end_a_film_reads_as_expired_with_no_connection() {
    let mut phone = Phone::started(true);
    phone.ask(DownloadOp::Add, film(7));
    phone.report(film(7), TransferState::Done, None);
    phone.online = false;
    phone.mono += DAY;
    phone.send(Vec::new());
    assert_eq!(phone.states(), [DownloadState::Expired]);
}

#[test]
fn wifi_only_reaches_what_is_moving_with_no_new_grant_and_is_kept() {
    let mut phone = Phone::started(true);
    phone.ask(DownloadOp::Add, film(7));
    phone.told.clear();
    phone.act(Action::DownloadsWifiOnly { on: false });
    let file = phone.told[0].2.clone().unwrap();
    assert!(!file.wifi_only);
    assert_eq!(phone.asked.len(), 1);
    phone.restart();
    assert!(!phone.view.clone().unwrap().wifi_only);
}

#[test]
fn sign_out_takes_every_file_with_it() {
    let mut phone = Phone::started(true);
    phone.ask(DownloadOp::Add, film(7));
    phone.report(film(7), TransferState::Done, None);
    phone.told.clear();
    phone.act(Action::SignOut { everywhere: false });
    assert_eq!(phone.ops(), [TransferOp::Remove]);
    assert!(phone.view.clone().unwrap().items.is_empty());
    assert!(phone.kept().items.is_empty());
}

#[test]
fn a_host_that_keeps_only_downloads_sends_pages_and_commands_as_with_no_layer() {
    let mut phone = Phone::new(true);
    phone.only_downloads();
    phone.send(Vec::new());
    phone.ask(DownloadOp::Add, film(7));
    phone.report(film(7), TransferState::Done, None);
    assert_eq!(phone.states(), [DownloadState::Done]);
    assert_eq!(phone.store.keys().collect::<Vec<_>>(), ["saved.pb"]);
    assert!(!phone.paths.contains(&"/v1/changes".to_string()));

    // A rating goes out at once and by itself, where the whole layer would hold it.
    phone.paths.clear();
    let command = serde_json::from_value(json!({
        "command": "rate", "title": "movie:7", "rating": "up"
    }))
    .unwrap();
    phone.act(Action::Command { command });
    assert_eq!(phone.paths, ["/v1/commands"]);
}

#[test]
fn pausing_while_a_grant_is_in_flight_does_not_retry_the_paused_download() {
    let mut phone = Phone::started(true);
    let add = Action::Download {
        op: DownloadOp::Add,
        title: film(7),
        episode: None,
        card: Some(DownloadCard {
            name: "A film".into(),
            episode_name: None,
            image: None,
            runtime_min: None,
        }),
    };
    let out = phone.step(vec![Event {
        id: None,
        body: EventBody::Action { action: add },
    }]);
    let grant_id = out
        .effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Http { path, .. } if path == "/v1/downloads" => Some(effect.id.clone()),
            _ => None,
        })
        .expect("grant request in flight");

    // Viewer pauses before the grant request comes back.
    let pause = Action::Download {
        op: DownloadOp::Pause,
        title: film(7),
        episode: None,
        card: None,
    };
    phone.step(vec![Event {
        id: None,
        body: EventBody::Action { action: pause },
    }]);
    assert_eq!(phone.states(), [DownloadState::Paused]);

    // The in-flight grant request fails transiently while offline, then the network comes back.
    phone.send(vec![Event {
        id: Some(grant_id),
        body: EventBody::HttpFailed {
            reason: NoAnswerReason::Offline,
        },
    }]);
    phone.mono += 120_000;
    phone.network(true);
    assert_eq!(phone.states(), [DownloadState::Paused]);
    assert!(
        phone.asked.is_empty(),
        "a paused download must not be re-queued for grant retries: {:?}",
        phone.asked
    );
}

#[test]
fn wifi_only_reaches_an_expired_download_restarted_by_a_renewed_grant() {
    let mut phone = Phone::started(true);
    phone.ask(DownloadOp::Add, film(7));
    phone.report(film(7), TransferState::Done, None);

    // Expire locally, then restart online with a renewed grant for the same file.
    phone.online = false;
    phone.mono += DAY;
    phone.send(Vec::new());
    assert_eq!(phone.states(), [DownloadState::Expired]);

    phone.online = true;
    phone.grant = Box::new(|ask| {
        let grant = grant(ask.title, None, 'a', NOW + 3 * DAY);
        (200, Wire::Proto.write(&grant))
    });
    phone.restart();
    assert_eq!(phone.states(), [DownloadState::Queued]);
    assert_eq!(phone.ops(), [TransferOp::Start]);

    // Toggling wifi_only while the host is re-checking/moving it must reach the transfer.
    phone.told.clear();
    phone.act(Action::DownloadsWifiOnly { on: false });
    assert_eq!(
        phone.ops(),
        [TransferOp::Start],
        "wifi_only change must reach a renewed transfer: {:?}",
        phone.told
    );
    assert!(!phone.told[0].2.as_ref().unwrap().wifi_only);
}

#[test]
fn a_stale_transfer_of_another_profile_does_not_request_a_grant_under_the_active_profile() {
    let mut phone = Phone::started(true);
    phone.ask(DownloadOp::Add, film(7));
    phone.report(film(7), TransferState::Running, Some(100));

    // Switch to another profile while p1's transfer is still moving on the host.
    phone.session = Wire::Proto.write(&KeptSession {
        refresh_token: "rt".into(),
        user_id: "u1".into(),
        email: "a@b.example".into(),
        profile: Some("p2".into()),
        kids: false,
        seen_ms: None,
    });
    phone.restart();
    assert!(phone.asked.is_empty());
    assert!(phone.told.is_empty());

    // Host reports p1's transfer went stale while p2 is active.
    phone.send(vec![Event {
        id: None,
        body: EventBody::Transfer {
            key: key_of(SCOPE, film(7), None),
            state: TransferState::Stale,
            bytes: None,
        },
    }]);
    assert!(
        phone.asked.is_empty(),
        "p2 must not ask /v1/downloads for p1's title: {:?}",
        phone.asked
    );
    assert!(
        phone.told.is_empty(),
        "p2's grant must not restart p1's transfer: {:?}",
        phone.told
    );

    // Switching back to p1 asks for p1's fresh grant under p1's own session.
    phone.session = Some(session());
    phone.restart();
    assert_eq!(phone.asked.len(), 1);
    assert_eq!(phone.asked[0].title, film(7));
    assert_eq!(phone.ops(), [TransferOp::Start]);
}

#[test]
fn a_stale_transfer_before_entering_a_profile_does_not_arm_a_zero_wake() {
    let mut phone = Phone::started(true);
    phone.ask(DownloadOp::Add, film(7));
    phone.report(film(7), TransferState::Running, Some(100));

    // Restart signed in on the profile picker (no active profile scope).
    phone.session = Wire::Proto.write(&KeptSession {
        refresh_token: "rt".into(),
        user_id: "u1".into(),
        email: "a@b.example".into(),
        profile: None,
        kids: false,
        seen_ms: None,
    });
    phone.restart();
    assert!(!phone.signed_in);

    let out = phone.step(vec![Event {
        id: None,
        body: EventBody::Transfer {
            key: key_of(SCOPE, film(7), None),
            state: TransferState::Stale,
            bytes: None,
        },
    }]);
    assert_ne!(
        out.next_wake_ms,
        Some(0),
        "a stale transfer with no active profile must not spin next_wake_ms at 0"
    );
}

/// The session is in another profile, which says nothing about this film.
#[test]
fn a_grant_asked_for_in_the_wrong_profile_waits_and_does_not_fail_the_film() {
    let mut phone = Phone::started(true);
    phone.grant = Box::new(|_| error(409, ErrorCode::Conflict));
    phone.ask(DownloadOp::Add, film(7));
    assert_eq!(phone.states(), [DownloadState::WaitingConnection]);
}
