//! A protobuf handle against a JSON handle (decision 82).
//!
//! Only built with `--features proto`. Two cores open from the same config, one per wire, and go
//! through the same script: kept secrets, hello, sign in, profiles, a refusal. Every server answer
//! is one typed value, written on each handle's own wire. The two answers of each step must be
//! the same once the wire's own marks are taken out: the `Accept` and `Content-Type` headers, and
//! request bodies, which are compared as the values they decode to on their wire.
#![cfg(feature = "proto")]

use std::fs;
use std::path::Path;

use contract::Body;
use contract::account::{PasswordSignIn, ProfileList, SignedIn};
use contract::core_msg::{
    Action, CoreConfig, CoreIn, CoreInTag, CoreOut, EffectBody, Event, EventBody,
};
use contract::error::ErrorBody;
use contract::hello::Hello;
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

/// Two cores, one per wire, stepped together.
struct Twin {
    json: Core,
    proto: Core,
    mono_ms: u64,
}

impl Twin {
    fn open() -> Self {
        let config: CoreConfig = fixture("CoreConfig.web.json");
        Self {
            json: Core::open_with(config.clone(), Wire::Json).unwrap(),
            proto: Core::open_with(config, Wire::Proto).unwrap(),
            mono_ms: 0,
        }
    }

    /// One step of both, with the events each wire is given.
    fn step(&mut self, events: impl Fn(Wire) -> Vec<Event>) -> (CoreOut, CoreOut) {
        self.mono_ms += 1;
        let input = |events| CoreIn {
            contract: WireDate::current(),
            tag: CoreInTag::default(),
            now_ms: 1_793_836_800_000 + self.mono_ms,
            mono_ms: self.mono_ms,
            events,
        };
        let json = self.json.step(input(events(Wire::Json)));
        let proto = self.proto.step(input(events(Wire::Proto)));
        same(&json, &proto);
        (json, proto)
    }

    /// Both answer the request to `path` with `value`, each on its own wire.
    fn answer<T: Wired>(
        &mut self,
        out: &CoreOut,
        path: &str,
        status: u32,
        value: &T,
    ) -> (CoreOut, CoreOut) {
        let id = request_id(out, path);
        self.step(|wire| {
            vec![Event {
                id: Some(id.clone()),
                body: EventBody::HttpDone {
                    status,
                    headers: Default::default(),
                    body: Some(wire.write(value).unwrap()),
                },
            }]
        })
    }
}

fn request_id(out: &CoreOut, path: &str) -> String {
    out.effects
        .iter()
        .find(|effect| matches!(&effect.body, EffectBody::Http { path: p, .. } if p == path))
        .map(|effect| effect.id.clone())
        .unwrap_or_else(|| panic!("no request for {path} in {out:?}"))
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

/// The wire's own marks taken out: `Accept`, `Content-Type` and request bodies.
fn unmarked(out: &CoreOut) -> CoreOut {
    let mut out = out.clone();
    for effect in &mut out.effects {
        if let EffectBody::Http { headers, body, .. } = &mut effect.body {
            headers.remove("Accept");
            headers.remove("Content-Type");
            *body = body.as_ref().map(|_| Body::default());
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

/// Through hello, with no kept session.
fn started() -> (Twin, CoreOut) {
    let mut twin = Twin::open();
    let (first, _) = twin.step(|_| Vec::new());
    let kept = first.effects[1].id.clone();
    twin.step(|_| {
        vec![Event {
            id: Some(kept.clone()),
            body: EventBody::SecretDone { value: None },
        }]
    });
    let hello: Hello = fixture("Hello.basic.json");
    let (out, _) = twin.answer(&first, "/v1/hello", 200, &hello);
    assert!(
        out.view
            .as_ref()
            .and_then(|view| view.hello.as_ref())
            .is_some()
    );
    (twin, out)
}

fn sign_in(twin: &mut Twin) -> CoreOut {
    let (out, proto) = twin.step(|_| {
        vec![Event {
            id: Some("s1".to_string()),
            body: EventBody::Action {
                action: Action::SignIn {
                    email: "a@b.example".to_string(),
                    password: "a password".to_string(),
                },
            },
        }]
    });
    let by_json: PasswordSignIn = sent(&out, "/v1/auth/password", Wire::Json);
    let by_proto: PasswordSignIn = sent(&proto, "/v1/auth/password", Wire::Proto);
    assert_eq!(by_json, by_proto);
    out
}

#[test]
fn a_protobuf_handle_asks_for_protobuf_and_reads_a_protobuf_hello() {
    started();
}

#[test]
fn a_protobuf_handle_signs_in_and_reads_its_profiles_as_a_json_handle_does() {
    let (mut twin, _) = started();
    let out = sign_in(&mut twin);
    let tokens: SignedIn = fixture("SignedIn.basic.json");
    let (out, _) = twin.answer(&out, "/v1/auth/password", 200, &tokens);
    assert!(
        out.view
            .as_ref()
            .and_then(|view| view.session.as_ref())
            .is_some()
    );
    let profiles: ProfileList = fixture("ProfileList.basic.json");
    let (out, _) = twin.answer(&out, "/v1/profiles", 200, &profiles);
    let shown = out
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
        let out = sign_in(&mut twin);
        let refusal: ErrorBody = fixture(name);
        twin.answer(&out, "/v1/auth/password", status, &refusal);
    }
}
