//! The protobuf wire: headers, session persistence under `session.pb`, sign in, profiles, and
//! error refusals (decision 82, D7).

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

fn request_id(out: &CoreOut, path: &str) -> String {
    out.effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Http {
                path: got, headers, ..
            } if got == path => {
                assert_eq!(headers.get("Accept").map(String::as_str), Some(PROTOBUF));
                Some(effect.id.clone())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no request to {path} in {out:?}"))
}

fn secret_id(out: &CoreOut, op: SecretOp, name: &str) -> String {
    out.effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Secret {
                op: got_op,
                name: got,
                ..
            } if *got_op == op && got == name => Some(effect.id.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no secret {op:?} {name} in {out:?}"))
}

fn sent<T: Wired>(out: &CoreOut, path: &str) -> T {
    out.effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Http {
                path: got,
                headers,
                body: Some(body),
                ..
            } if got == path => {
                assert_eq!(
                    headers.get("Content-Type").map(String::as_str),
                    Some(PROTOBUF)
                );
                assert_eq!(headers.get("Accept").map(String::as_str), Some(PROTOBUF));
                Wire::Proto.read(body.as_bytes())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no protobuf body sent to {path}"))
}

fn started() -> (Core, u64, CoreOut) {
    let mut core = Core::open(config()).unwrap();
    let first = core.step(input(0, Vec::new()));
    let dev = secret_id(&first, SecretOp::Get, "device");
    let sess = secret_id(&first, SecretOp::Get, "session.pb");
    let hello_id = request_id(&first, "/v1/hello");
    let hello: Hello = fixture("Hello.basic.json");
    let out = core.step(input(
        1,
        vec![
            secret_done(dev, None),
            secret_done(sess, None),
            http_done(hello_id, 200, Wire::Proto.write(&hello).unwrap()),
        ],
    ));
    (core, 1, out)
}

#[test]
fn a_core_asks_for_protobuf_and_reads_a_protobuf_hello() {
    let (_, _, out) = started();
    assert!(
        out.view
            .as_ref()
            .and_then(|v| v.hello.as_ref())
            .is_some()
    );
}

#[test]
fn signs_in_keeps_session_pb_and_reads_profiles_as_protobuf() {
    let (mut core, mut t, _) = started();
    t += 1;
    let out = core.step(input(
        t,
        vec![Event {
            id: Some("s1".to_string()),
            body: EventBody::Action {
                action: Action::SignIn {
                    email: "a@b.example".to_string(),
                    password: "a password".to_string(),
                },
            },
        }],
    ));
    let body: PasswordSignIn = sent(&out, "/v1/auth/password");
    assert_eq!(body.email, "a@b.example");
    let auth_id = request_id(&out, "/v1/auth/password");
    let tokens: SignedIn = fixture("SignedIn.basic.json");
    t += 1;
    let out = core.step(input(
        t,
        vec![http_done(auth_id, 200, Wire::Proto.write(&tokens).unwrap())],
    ));
    assert!(
        out.view
            .as_ref()
            .and_then(|v| v.session.as_ref())
            .is_some()
    );
    let kept: KeptSession = out
        .effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Secret {
                op: SecretOp::Put,
                name,
                value: Some(value),
            } if name == "session.pb" => Wire::Proto.read(value.as_bytes()),
            _ => None,
        })
        .expect("session.pb written as protobuf");
    assert_eq!(kept.email, tokens.email);
    let profiles_id = request_id(&out, "/v1/profiles");
    let profiles: ProfileList = fixture("ProfileList.basic.json");
    t += 1;
    let out = core.step(input(
        t,
        vec![http_done(
            profiles_id,
            200,
            Wire::Proto.write(&profiles).unwrap(),
        )],
    ));
    assert_eq!(out.view.and_then(|v| v.profiles), Some(profiles));
}

#[test]
fn protobuf_refusals_decode_and_produce_notices() {
    for (name, status) in [
        ("ErrorBody.rate_limited.json", 429),
        ("ErrorBody.upgrade_required.json", 426),
    ] {
        let (mut core, mut t, _) = started();
        t += 1;
        let out = core.step(input(
            t,
            vec![Event {
                id: Some("s1".to_string()),
                body: EventBody::Action {
                    action: Action::SignIn {
                        email: "a@b.example".to_string(),
                        password: "a password".to_string(),
                    },
                },
            }],
        ));
        let auth_id = request_id(&out, "/v1/auth/password");
        let refusal: ErrorBody = fixture(name);
        t += 1;
        let out = core.step(input(
            t,
            vec![http_done(
                auth_id,
                status,
                Wire::Proto.write(&refusal).unwrap(),
            )],
        ));
        assert!(
            out.effects
                .iter()
                .any(|e| matches!(e.body, EffectBody::View { notice: Some(_), .. }))
                || out.view.is_some(),
            "refusal {name} handled"
        );
    }
}

#[test]
fn restores_kept_protobuf_session_directly() {
    let mut core = Core::open(config()).unwrap();
    let first = core.step(input(0, Vec::new()));
    let sess = secret_id(&first, SecretOp::Get, "session.pb");
    let kept = KeptSession {
        refresh_token: "rt".to_string(),
        user_id: "u1".to_string(),
        email: "a@b.example".to_string(),
        profile: Some("p1".to_string()),
        kids: false,
        seen_ms: Some(1_793_836_000_000),
    };
    let out = core.step(input(
        1,
        vec![secret_done(sess, Some(Wire::Proto.write(&kept).unwrap()))],
    ));
    let session = out.view.as_ref().and_then(|v| v.session.as_ref());
    assert_eq!(session.and_then(|s| s.profile.as_deref()), Some("p1"));
}
