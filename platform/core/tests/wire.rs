//! A protobuf handle against a JSON handle (decision 82).
//!
//! Only built with `--features proto`. Two cores open from the same config, one per wire, and go
//! through the same script: kept secrets, hello, sign in, profiles, a refusal. Every server answer
//! is one typed value, written on each handle's own wire. The two answers of each step must be
//! the same once the wire's own marks are taken out: the `Accept` and `Content-Type` headers,
//! request bodies (compared as the values they decode to on their wire), the name of the session
//! secret, and effect ids, which move by one on a protobuf handle because it also reads the session
//! an earlier wire kept.
//!
//! The last tests are that move: a protobuf handle finds a session kept as JSON, keeps it again
//! as protobuf under its own name, and deletes the JSON copy.
#![cfg(feature = "proto")]

use std::fs;
use std::path::Path;

use contract::Body;
use contract::account::{PasswordSignIn, ProfileList, SignedIn};
use contract::core_msg::{
    Action, CoreConfig, CoreIn, CoreInTag, CoreOut, EffectBody, Event, EventBody, SecretOp,
};
use contract::error::ErrorBody;
use contract::hello::Hello;
use contract::kept::KeptSession;
use contract::version::WireDate;
use platform_core::wire::{PROTOBUF, Wired};
use platform_core::{Core, Step, Wire};
use serde::de::DeserializeOwned;

fn fixture<T: DeserializeOwned>(name: &str) -> T {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../contract/fixtures/2026-11-05/valid")
        .join(name);
    serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap()
}

fn config() -> CoreConfig {
    fixture("CoreConfig.web.json")
}

fn input(mono_ms: u64, events: Vec<Event>) -> CoreIn {
    CoreIn {
        contract: WireDate::current(),
        tag: CoreInTag::default(),
        now_ms: 1_793_836_800_000 + mono_ms,
        mono_ms,
        events,
    }
}

fn http_done(id: String, status: u32, body: Body) -> Event {
    Event {
        id: Some(id),
        body: EventBody::HttpDone {
            status,
            headers: Default::default(),
            body: Some(body),
        },
    }
}

fn secret_done(id: String, value: Option<Body>) -> Event {
    Event {
        id: Some(id),
        body: EventBody::SecretDone { value },
    }
}

/// The answers of one step, one per wire.
struct Outs {
    json: CoreOut,
    proto: CoreOut,
}

/// Two cores, one per wire, stepped together.
struct Twin {
    json: Core,
    proto: Core,
    mono_ms: u64,
}

impl Twin {
    fn open() -> Self {
        Self {
            json: Core::open_with(config(), Wire::Json).unwrap(),
            proto: Core::open_with(config(), Wire::Proto).unwrap(),
            mono_ms: 0,
        }
    }

    /// One step of both, with the events each wire is given, and the two answers compared.
    fn step(&mut self, json: Vec<Event>, proto: Vec<Event>) -> Outs {
        self.mono_ms += 1;
        let outs = Outs {
            json: self.json.step(input(self.mono_ms, json)),
            proto: self.proto.step(input(self.mono_ms, proto)),
        };
        same(&outs.json, &outs.proto);
        outs
    }

    /// Both answer their own request to `path` with `value`, each on its own wire.
    fn answer<T: Wired>(&mut self, outs: &Outs, path: &str, status: u32, value: &T) -> Outs {
        let json = http_done(
            request_id(&outs.json, path),
            status,
            Wire::Json.write(value).unwrap(),
        );
        let proto = http_done(
            request_id(&outs.proto, path),
            status,
            Wire::Proto.write(value).unwrap(),
        );
        self.step(vec![json], vec![proto])
    }
}

fn request_id(out: &CoreOut, path: &str) -> String {
    out.effects
        .iter()
        .find(|effect| matches!(&effect.body, EffectBody::Http { path: p, .. } if p == path))
        .map(|effect| effect.id.clone())
        .unwrap_or_else(|| panic!("no request for {path} in {out:?}"))
}

fn secret_id(out: &CoreOut, op: SecretOp, name: &str) -> String {
    out.effects
        .iter()
        .find(|effect| {
            matches!(&effect.body, EffectBody::Secret { op: o, name: n, .. } if *o == op && n == name)
        })
        .map(|effect| effect.id.clone())
        .unwrap_or_else(|| panic!("no {op:?} of the secret {name} in {out:?}"))
}

/// The body of the request to `path`, read on `wire`.
fn sent<T: Wired>(out: &CoreOut, path: &str, wire: Wire) -> T {
    out.effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Http {
                path: p,
                body: Some(body),
                ..
            } if p == path => wire.read(body.as_bytes()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no readable body for {path} on {wire:?}"))
}

/// The wire's own marks taken out.
fn unmarked(out: &CoreOut) -> CoreOut {
    let mut out = out.clone();
    for effect in &mut out.effects {
        effect.id = String::new();
        match &mut effect.body {
            EffectBody::Http { headers, body, .. } => {
                headers.remove("Accept");
                headers.remove("Content-Type");
                *body = body.as_ref().map(|_| Body::default());
            }
            EffectBody::Secret { name, value, .. } => {
                if name == Wire::Proto.session_secret() {
                    *name = Wire::Json.session_secret().to_string();
                }
                *value = value.as_ref().map(|_| Body::default());
            }
            _ => {}
        }
    }
    out
}

fn same(json: &CoreOut, proto: &CoreOut) {
    assert_eq!(
        unmarked(json),
        unmarked(proto),
        "the two wires decided differently"
    );
    for effect in &proto.effects {
        if let EffectBody::Http {
            headers,
            body,
            path,
            ..
        } = &effect.body
        {
            assert_eq!(
                headers.get("Accept").map(String::as_str),
                Some(PROTOBUF),
                "{path}"
            );
            if body.is_some() {
                assert_eq!(
                    headers.get("Content-Type").map(String::as_str),
                    Some(PROTOBUF)
                );
            }
        }
    }
    for effect in &json.effects {
        if let EffectBody::Http { headers, .. } = &effect.body {
            assert!(
                !headers.contains_key("Accept"),
                "a JSON handle asks for nothing new"
            );
        }
    }
}

/// Through hello, with no kept session on either wire.
fn started() -> (Twin, Outs) {
    let mut twin = Twin::open();
    let first = twin.step(Vec::new(), Vec::new());
    let json = secret_id(&first.json, SecretOp::Get, "session");
    let proto = secret_id(&first.proto, SecretOp::Get, "session.pb");
    // The protobuf handle keeps nothing, so it reads what a JSON handle kept, once.
    twin.mono_ms += 1;
    let asked = twin
        .proto
        .step(input(twin.mono_ms, vec![secret_done(proto, None)]));
    let earlier = secret_id(&asked, SecretOp::Get, "session");
    twin.step(
        vec![secret_done(json, None)],
        vec![secret_done(earlier, None)],
    );
    let hello: Hello = fixture("Hello.basic.json");
    let outs = twin.answer(&first, "/v1/hello", 200, &hello);
    assert!(
        outs.json
            .view
            .as_ref()
            .and_then(|view| view.hello.as_ref())
            .is_some()
    );
    (twin, outs)
}

fn sign_in(twin: &mut Twin) -> Outs {
    let press = || {
        vec![Event {
            id: Some("s1".to_string()),
            body: EventBody::Action {
                action: Action::SignIn {
                    email: "a@b.example".to_string(),
                    password: "a password".to_string(),
                },
            },
        }]
    };
    let outs = twin.step(press(), press());
    let by_json: PasswordSignIn = sent(&outs.json, "/v1/auth/password", Wire::Json);
    let by_proto: PasswordSignIn = sent(&outs.proto, "/v1/auth/password", Wire::Proto);
    assert_eq!(by_json, by_proto);
    outs
}

#[test]
fn a_protobuf_handle_asks_for_protobuf_and_reads_a_protobuf_hello() {
    started();
}

#[test]
fn a_protobuf_handle_signs_in_and_reads_its_profiles_as_a_json_handle_does() {
    let (mut twin, _) = started();
    let outs = sign_in(&mut twin);
    let tokens: SignedIn = fixture("SignedIn.basic.json");
    let outs = twin.answer(&outs, "/v1/auth/password", 200, &tokens);
    assert!(
        outs.json
            .view
            .as_ref()
            .and_then(|view| view.session.as_ref())
            .is_some()
    );
    // The session is kept on each handle's own wire, under its own name.
    let kept = |out: &CoreOut, wire: Wire| -> KeptSession {
        out.effects
            .iter()
            .find_map(|effect| match &effect.body {
                EffectBody::Secret {
                    op: SecretOp::Put,
                    name,
                    value: Some(value),
                } if name == wire.session_secret() => wire.read(value.as_bytes()),
                _ => None,
            })
            .expect("the session is kept")
    };
    assert_eq!(kept(&outs.json, Wire::Json), kept(&outs.proto, Wire::Proto));
    let profiles: ProfileList = fixture("ProfileList.basic.json");
    let outs = twin.answer(&outs, "/v1/profiles", 200, &profiles);
    let shown = outs
        .json
        .view
        .and_then(|view| view.profiles)
        .expect("the profiles are shown");
    assert_eq!(shown, profiles);
}

#[test]
fn a_protobuf_refusal_reads_as_the_json_one() {
    for (name, status) in [
        ("ErrorBody.rate_limited.json", 429),
        ("ErrorBody.upgrade_required.json", 426),
    ] {
        let (mut twin, _) = started();
        let outs = sign_in(&mut twin);
        let refusal: ErrorBody = fixture(name);
        twin.answer(&outs, "/v1/auth/password", status, &refusal);
    }
}

fn kept_session() -> KeptSession {
    KeptSession {
        refresh_token: "rt".to_string(),
        user_id: "u1".to_string(),
        email: "a@b.example".to_string(),
        profile: Some("p1".to_string()),
        kids: false,
        seen_ms: Some(1_793_836_000_000),
    }
}

/// A protobuf handle's first steps, with its own kept session absent and the JSON one as given.
fn moved(earlier: Option<Body>) -> (Core, CoreOut) {
    let mut core = Core::open_with(config(), Wire::Proto).unwrap();
    let first = core.step(input(0, Vec::new()));
    let own = secret_id(&first, SecretOp::Get, "session.pb");
    let asked = core.step(input(1, vec![secret_done(own, None)]));
    let earlier_id = secret_id(&asked, SecretOp::Get, "session");
    let out = core.step(input(2, vec![secret_done(earlier_id, earlier)]));
    (core, out)
}

fn deletes_legacy_session(out: &CoreOut) -> bool {
    out.effects.iter().any(|effect| {
        matches!(&effect.body,
            EffectBody::Secret { op: SecretOp::Delete, name, .. } if name == "session"
        )
    })
}

#[test]
fn a_session_kept_as_json_is_kept_again_as_protobuf_and_the_json_goes() {
    let json = Wire::Json.write(&kept_session()).unwrap();
    let (mut core, out) = moved(Some(json));
    let session = out.view.as_ref().and_then(|view| view.session.as_ref());
    assert_eq!(
        session.and_then(|session| session.profile.as_deref()),
        Some("p1"),
        "the viewer is not signed out by the move: {out:?}"
    );
    let put = out
        .effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Secret {
                op: SecretOp::Put,
                name,
                value: Some(value),
            } if name == "session.pb" => Some(value.clone()),
            _ => None,
        })
        .expect("the session is kept again under its protobuf name");
    let again: KeptSession = Wire::Proto.read(put.as_bytes()).expect("as protobuf");
    assert_eq!(again.refresh_token, "rt");
    assert_eq!(again.profile.as_deref(), Some("p1"));
    assert!(!deletes_legacy_session(&out));
    let put_id = secret_id(&out, SecretOp::Put, "session.pb");
    let ack = core.step(input(3, vec![secret_done(put_id, None)]));
    assert!(deletes_legacy_session(&ack));
}

#[test]
fn a_failed_session_migration_leaves_the_json_session() {
    for body in [EventBody::Unsupported, EventBody::Cancelled] {
        let json = Wire::Json.write(&kept_session()).unwrap();
        let (mut core, out) = moved(Some(json));
        let id = secret_id(&out, SecretOp::Put, "session.pb");
        let failed = core.step(input(3, vec![Event { id: Some(id), body }]));
        assert!(!deletes_legacy_session(&out));
        assert!(!deletes_legacy_session(&failed));
    }
}

#[test]
fn with_no_session_kept_on_either_wire_a_protobuf_handle_keeps_nothing_and_deletes_nothing() {
    let (_, out) = moved(None);
    assert!(
        out.effects
            .iter()
            .all(|effect| !matches!(&effect.body, EffectBody::Secret { .. })),
        "{out:?}"
    );
}

#[test]
fn a_protobuf_handle_reads_its_own_kept_session_and_never_asks_for_the_json_one() {
    let mut core = Core::open_with(config(), Wire::Proto).unwrap();
    let first = core.step(input(0, Vec::new()));
    let own = secret_id(&first, SecretOp::Get, "session.pb");
    let body = Wire::Proto.write(&kept_session()).unwrap();
    let out = core.step(input(1, vec![secret_done(own, Some(body))]));
    assert!(
        out.view
            .and_then(|view| view.session)
            .is_some_and(|session| session.profile.as_deref() == Some("p1"))
    );
    assert!(out.effects.iter().all(|effect| !matches!(
        &effect.body,
        EffectBody::Secret { name, .. } if name == "session"
    )));
}

#[test]
fn ending_a_protobuf_session_also_removes_any_leftover_json_copy() {
    let mut core = Core::open_with(config(), Wire::Proto).unwrap();
    let first = core.step(input(0, Vec::new()));
    let own = secret_id(&first, SecretOp::Get, "session.pb");
    let kept = Wire::Proto.write(&kept_session()).unwrap();
    core.step(input(1, vec![secret_done(own, Some(kept))]));

    let out = core.step(input(
        2,
        vec![Event {
            id: None,
            body: EventBody::Action {
                action: Action::SignOut { everywhere: false },
            },
        }],
    ));
    assert!(deletes_legacy_session(&out));
    secret_id(&out, SecretOp::Delete, "session.pb");
}
