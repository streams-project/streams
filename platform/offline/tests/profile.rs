//! The layer around a real core while the profile changes: no command of the viewer is lost, and
//! none reaches another profile.

use contract::Body;
use contract::account::{ProfileEntered, ProfileList, SignedIn};
use contract::command::CommandBatch;
use contract::core_msg::{CoreIn, CoreInTag, CoreOut, EffectBody, Event, EventBody, StoreOp};
use contract::error::ErrorBody;
use contract::kept::KeptCommand;
use contract::version::WireDate;
use core_rules::wire::Wired;
use core_rules::{Step as _, Wire};
use offline::Machine;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const COMMANDS: &str = "/v1/commands";
const PROFILES: &str = "/v1/profiles";

/// A host with a store and no network of its own: a test answers each request.
struct Host {
    machine: Machine,
    at: u64,
    /// Requests with no answer, oldest first.
    open: Vec<(String, String, Option<Body>)>,
    /// What the store was given to keep.
    kept: Vec<KeptCommand>,
    wake: Option<u64>,
}

fn ev(value: Value) -> Event {
    serde_json::from_value(value).unwrap()
}

fn pb<T: Wired + serde::de::DeserializeOwned>(value: Value) -> Body {
    let typed: T = serde_json::from_value(value).unwrap();
    Wire::Proto.write(&typed).unwrap()
}

fn row(id: &str) -> Value {
    json!({"id": id, "name": "A", "kids": false, "main": id == "p1", "has_pin": false})
}

impl Host {
    /// Signed in and inside `p1`.
    fn inside_p1() -> Self {
        let config = json!({
            "contract": "2026-11-05", "type": "core_config", "class": "web", "form": "desktop",
            "mode": "local", "app": "a", "version": "1.0.0", "os": "o",
            "seed": "00112233445566778899aabbccddeeff",
            "layer": {"boot_id": "boot-1", "storage_bytes": 1_000_000},
        });
        let machine = Machine::open(serde_json::from_value(config).unwrap()).unwrap();
        let mut host = Self {
            machine,
            at: 0,
            open: Vec::new(),
            kept: Vec::new(),
            wake: None,
        };
        host.step(Vec::new());
        host.act(json!({"action": "sign_in", "email": "a@b.example", "password": "x"}));
        host.answer("/v1/auth/password", 200, Some(Self::tokens()));
        host.act(json!({"action": "enter_profile", "profile": "p1"}));
        host.let_in("p1");
        host
    }

    fn tokens() -> Body {
        pb::<SignedIn>(
            json!({"user_id": "u1", "email": "a@b.example", "access_token": "at",
            "refresh_token": "rt", "expires_in": 3_600}),
        )
    }

    fn step(&mut self, events: Vec<Event>) {
        self.at += 1;
        let out = self.machine.step(CoreIn {
            contract: WireDate::current(),
            tag: CoreInTag::default(),
            now_ms: 1_793_836_800_000 + self.at,
            mono_ms: self.at,
            events,
        });
        self.take(out);
    }

    /// The store and the secrets answer at once, empty. A request waits for the test.
    fn take(&mut self, out: CoreOut) {
        self.wake = out.next_wake_ms;
        let mut answers = Vec::new();
        for effect in out.effects {
            let id = Some(effect.id.clone());
            match effect.body {
                EffectBody::Http { path, body, .. } => self.open.push((effect.id, path, body)),
                EffectBody::Secret { .. } => answers.push(Event {
                    id,
                    body: EventBody::SecretDone { value: None },
                }),
                EffectBody::Store { op, value, .. } => {
                    let read = |body: &Body| Wire::Proto.read::<KeptCommand>(body.as_bytes());
                    if op == StoreOp::Put {
                        let command = value.as_ref().and_then(read);
                        self.kept
                            .extend(command.filter(|kept| !kept.op.op_id.is_empty()));
                    }
                    answers.push(Event {
                        id,
                        body: EventBody::StoreDone {
                            value: None,
                            keys: Vec::new(),
                        },
                    });
                }
                _ => {}
            }
        }
        if !answers.is_empty() {
            self.step(answers);
        }
    }

    fn act(&mut self, action: Value) {
        self.step(vec![ev(
            json!({"id": "a", "type": "action", "action": action}),
        )]);
    }

    fn waits(&self, path: &str) -> usize {
        self.open.iter().filter(|(_, p, _)| p == path).count()
    }

    fn answer(&mut self, path: &str, status: u32, body: Option<Body>) -> Option<Body> {
        let at = self.open.iter().position(|(_, p, _)| p == path);
        let (id, _, sent) = self
            .open
            .remove(at.unwrap_or_else(|| panic!("{path} was not asked")));
        self.step(vec![Event {
            id: Some(id),
            body: EventBody::HttpDone {
                status,
                headers: BTreeMap::new(),
                body,
            },
        }]);
        sent
    }

    fn let_in(&mut self, name: &str) {
        let body = pb::<ProfileEntered>(json!({"profile": row(name), "home": "home"}));
        self.answer(&format!("/v1/profiles/{name}/enter"), 200, Some(body));
    }

    fn add_to_list(&mut self) {
        self.act(json!({"action": "command",
            "command": {"command": "list", "title": "movie:7", "in_list": true}}));
    }

    /// The op ids of the batch that waits for its answer.
    fn batch(&self) -> Vec<String> {
        let body = self.open.iter().find(|(_, path, _)| path == COMMANDS);
        let body = body
            .and_then(|(_, _, body)| body.as_ref())
            .expect("a batch");
        let batch = Wire::Proto.read::<CommandBatch>(body.as_bytes()).unwrap();
        batch.ops.into_iter().map(|op| op.op_id).collect()
    }

    fn conflict(&mut self, path: &str) {
        let error = pb::<ErrorBody>(json!({"code": "conflict", "label": "error.try_again",
            "build": "b"}));
        self.answer(path, 409, Some(error));
    }

    fn list_in(&mut self, active: &str) {
        let list = json!({"profiles": [row("p1"), row("p2")], "active": active});
        self.answer(PROFILES, 200, Some(pb::<ProfileList>(list)));
    }

    /// The host wakes the machine when it asked to be woken, and never later than this.
    fn until(&mut self, at: u64, done: impl Fn(&Self) -> bool) {
        while !done(self) {
            let wake = self.wake.expect("nothing will wake it again").max(self.at);
            assert!(wake <= at, "asleep until {wake}");
            self.at = wake;
            self.step(Vec::new());
        }
    }
}

#[test]
fn a_press_made_during_a_switch_and_a_renewal_is_kept_for_its_own_profile() {
    let mut host = Host::inside_p1();
    host.act(json!({"action": "enter_profile", "profile": "p2"}));
    // The changes of the last entry were asked for with a token the server refuses now.
    host.answer("/v1/changes", 401, None);
    host.add_to_list();
    let kept = host.kept.last().expect("nothing kept");
    assert_eq!(kept.scope.as_deref(), Some("u1/p1"));
    let op = kept.op.op_id.clone();

    host.let_in("p2");
    host.answer("/v1/auth/refresh", 200, Some(Host::tokens()));
    host.at += 60_000;
    host.step(Vec::new());
    assert_eq!(host.waits(COMMANDS), 0, "to another profile");
    host.act(json!({"action": "enter_profile", "profile": "p1"}));
    host.let_in("p1");
    host.until(host.at + 5_000, |host| host.waits(COMMANDS) == 1);
    assert_eq!(host.batch(), [op]);
}

#[test]
fn a_refused_batch_goes_again_once_its_own_profile_is_the_one_in_use() {
    let mut host = Host::inside_p1();
    host.add_to_list();
    host.until(host.at + 5_000, |host| host.waits(COMMANDS) == 1);
    let ops = host.batch();
    // Switched away from outside. The first look at where the session is fails.
    host.answer(PROFILES, 200, None);
    host.conflict(COMMANDS);
    host.answer(PROFILES, 503, None);
    host.until(host.at + 5_000, |host| host.waits(PROFILES) == 1);
    assert_eq!(host.waits(COMMANDS), 0, "nobody knows yet whose it is");
    // And back again, so the profile here never changed.
    host.list_in("p1");
    host.until(host.at + 5_000, |host| host.waits(COMMANDS) == 1);
    assert_eq!(host.batch(), ops, "the same ops under the same ids");

    // Refused over and over it does not hammer.
    let mut waits = Vec::new();
    for _ in 0..8 {
        host.conflict(COMMANDS);
        let from = host.at;
        host.list_in("p1");
        host.until(host.at + 61_000, |host| host.waits(COMMANDS) == 1);
        waits.push(host.at - from);
    }
    assert!(waits.iter().all(|wait| *wait >= 1_999), "{waits:?}");
    assert!(waits.is_sorted(), "{waits:?}");
}
