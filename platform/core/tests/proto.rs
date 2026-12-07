//! The step boundary on the binary wire decides what the typed boundary decides.
//!
//! The comparison is byte equality of one `contract.v1.CoreOut`: the typed path's
//! answer is written to the schema, and the proto path's answer is written by the
//! core itself. A difference anywhere in effects, view, wake or unsupported moves
//! a byte.

use contract::account::SignedIn;
use contract::core_msg::{CoreConfig, CoreIn};
use contract::play::PlayAnswer;
use contract::version::WIRE_VERSION;
use contract_proto::contract as p;
use contract_proto::convert::ProtoWire as _;
use contract_proto::prost::Message as _;
use platform_core::proto::{in_to_bytes, out_from_bytes, out_to_bytes, step_proto};
use platform_core::{BadMessage, Core, Step as _, Wire};
use serde_json::{Value, json};

const CONFIG: &str = r#"{"app":"a","class":"web","contract":"2026-11-05","form":"desktop",
  "mode":"local","os":"o","seed":"00112233445566778899aabbccddeeff","type":"core_config",
  "version":"1.0.0"}"#;

fn typed_core() -> Core {
    let config: CoreConfig = serde_json::from_str(CONFIG).unwrap();
    Core::open(config).unwrap()
}

fn proto_core() -> Core {
    let config: CoreConfig = serde_json::from_str(CONFIG).unwrap();
    let bytes = config.encode_proto().unwrap();
    Core::open_proto(&bytes).unwrap()
}

fn now(mono_ms: u64) -> u64 {
    1_793_836_800_000_u64 + mono_ms
}

fn pb<T: platform_core::wire::Wired + serde::de::DeserializeOwned>(value: Value) -> Vec<u8> {
    let typed: T = serde_json::from_value(value).unwrap();
    Wire::Proto.write(&typed).unwrap().0
}

/// One step on each path, from two cores built from the same seed, and the two
/// answers as the same bytes.
fn both(
    typed: &mut Core,
    proto: &mut Core,
    mono_ms: u64,
    events: Vec<p::Event>,
) -> Vec<u8> {
    let bytes = in_to_bytes(WIRE_VERSION, now(mono_ms), mono_ms, events);
    let decoded = CoreIn::decode_proto(&bytes).unwrap();
    let from_typed = out_to_bytes(typed.step(decoded)).unwrap();
    let from_proto = step_proto(proto, &bytes).unwrap();
    assert_eq!(
        out_from_bytes(&from_typed).unwrap(),
        out_from_bytes(&from_proto).unwrap(),
        "step {mono_ms}: the two paths answered differently"
    );
    assert_eq!(
        from_typed, from_proto,
        "step {mono_ms}: same message, different bytes"
    );
    from_proto
}

fn event(id: &str, body: p::event::Body) -> p::Event {
    p::Event {
        id: Some(id.to_string()),
        body: Some(body),
    }
}

/// Signs in on both paths at once, and gives back the last answer's bytes.
fn member(typed: &mut Core, proto: &mut Core) -> Vec<u8> {
    let first = both(typed, proto, 0, Vec::new());
    let out = out_from_bytes(&first).unwrap();
    let kept = out.effects[1].id.clone().unwrap();
    both(
        typed,
        proto,
        1,
        vec![event(
            &kept,
            p::event::Body::SecretDone(p::event::SecretDone { value: None }),
        )],
    );
    let out = both(
        typed,
        proto,
        2,
        vec![event(
            "s1",
            p::event::Body::Action(p::event::ActionEvent {
                action: Some(p::Action {
                    action: Some(p::action::Action::SignIn(p::action::SignIn {
                        email: Some("a@b.example".to_string()),
                        password: Some("x".to_string()),
                    })),
                }),
            }),
        )],
    );
    let out = out_from_bytes(&out).unwrap();
    let sign_in = out
        .effects
        .iter()
        .find(|effect| match &effect.body {
            Some(p::effect::Body::Http(http)) => http.path.as_deref() == Some("/v1/auth/password"),
            _ => false,
        })
        .and_then(|effect| effect.id.clone())
        .expect("a password request");
    let tokens = pb::<SignedIn>(json!({
        "user_id": "u1",
        "email": "a@b.example",
        "access_token": "at",
        "refresh_token": "rt",
        "expires_in": 3600,
    }));
    both(
        typed,
        proto,
        3,
        vec![event(
            &sign_in,
            p::event::Body::HttpDone(p::event::HttpDone {
                status: Some(200),
                headers: alloc_map(),
                body: Some(tokens),
            }),
        )],
    )
}

fn alloc_map() -> std::collections::BTreeMap<String, String> {
    std::collections::BTreeMap::new()
}

#[test]
fn the_two_paths_answer_the_same_bytes_from_the_first_step_to_a_signed_in_member() {
    let last = member(&mut typed_core(), &mut proto_core());
    let out = out_from_bytes(&last).unwrap();
    let session = out.view.and_then(|view| view.session).expect("a session");
    assert_eq!(session.state, Some(p::SessionState::SignedIn as i32));
    assert_eq!(session.email.as_deref(), Some("a@b.example"));
}

#[test]
fn the_first_answer_carries_the_four_effects_and_the_wait_route() {
    let out = out_from_bytes(&both(&mut typed_core(), &mut proto_core(), 0, Vec::new())).unwrap();
    assert_eq!(out.effects.len(), 4);
    let route = out.view.and_then(|view| view.route).expect("a route");
    assert_eq!(route.target, Some(p::Target::Wait as i32));
}

#[test]
fn an_event_arm_this_build_does_not_know_is_answered_unsupported() {
    let mut core = proto_core();
    step_proto(&mut core, &in_to_bytes(WIRE_VERSION, now(0), 0, Vec::new())).unwrap();
    // Field 90 is in no arm of the oneof, so prost keeps nothing and the body
    // arrives as no arm at all - the wire's form of an unknown `type`.
    let mut unknown = p::Event {
        id: Some("x1".to_string()),
        body: None,
    }
    .encode_to_vec();
    unknown.extend_from_slice(&[0xd0, 0x05, 0x01]);
    let mut message = p::CoreIn {
        contract: Some(p::ContractDate {
            ymd: Some(20_261_105),
        }),
        now_ms: Some(now(1)),
        mono_ms: Some(1),
        events: Vec::new(),
    }
    .encode_to_vec();
    message.push(0x22);
    message.push(u8::try_from(unknown.len()).unwrap());
    message.extend_from_slice(&unknown);
    let out = out_from_bytes(&step_proto(&mut core, &message).unwrap()).unwrap();
    assert_eq!(out.unsupported, ["x1"]);
}

#[test]
fn a_title_id_the_domain_cannot_hold_is_refused_and_changes_nothing() {
    let mut core = proto_core();
    step_proto(&mut core, &in_to_bytes(WIRE_VERSION, now(0), 0, Vec::new())).unwrap();
    let play = p::action::Play {
        title: Some(p::TitleKey {
            kind: p::TitleKind::Tv as i32,
            id: 9_999_999_999,
        }),
        episode: None,
    };
    let message = in_to_bytes(
        WIRE_VERSION,
        now(1),
        1,
        vec![event(
            "p1",
            p::event::Body::Action(p::event::ActionEvent {
                action: Some(p::Action {
                    action: Some(p::action::Action::Play(play)),
                }),
            }),
        )],
    );
    assert_eq!(step_proto(&mut core, &message), Err(BadMessage));
    // The step was refused whole, so the next one still answers.
    let after = out_from_bytes(
        &step_proto(&mut core, &in_to_bytes(WIRE_VERSION, now(2), 2, Vec::new())).unwrap(),
    )
    .unwrap();
    assert_eq!(
        after.contract,
        Some(p::ContractDate {
            ymd: Some(20_261_105)
        })
    );
}

#[test]
fn an_answer_with_no_status_is_refused_rather_than_given_one() {
    let mut core = proto_core();
    let first = out_from_bytes(
        &step_proto(&mut core, &in_to_bytes(WIRE_VERSION, now(0), 0, Vec::new())).unwrap(),
    )
    .unwrap();
    let hello = first.effects[2].id.clone().unwrap();
    let message = in_to_bytes(
        WIRE_VERSION,
        now(1),
        1,
        vec![event(
            &hello,
            p::event::Body::HttpDone(p::event::HttpDone {
                status: None,
                headers: alloc_map(),
                body: Some(b"{}".to_vec()),
            }),
        )],
    );
    assert_eq!(step_proto(&mut core, &message), Err(BadMessage));
}

#[test]
fn bytes_that_are_no_core_in_are_refused() {
    let mut core = proto_core();
    assert_eq!(
        step_proto(&mut core, b"not a message at all"),
        Err(BadMessage)
    );
    // A CoreIn with no contract date, no now and no mono: every one is required.
    let empty = p::CoreIn::default().encode_to_vec();
    assert_eq!(step_proto(&mut core, &empty), Err(BadMessage));
}

#[test]
fn protected_attempt_open_carries_key_delivery_identically_on_both_paths() {
    let mut typed = typed_core();
    let mut proto = proto_core();
    both(&mut typed, &mut proto, 0, Vec::new());

    let proto_play = vec![event(
        "p1",
        p::event::Body::Action(p::event::ActionEvent {
            action: Some(p::Action {
                action: Some(p::action::Action::Play(p::action::Play {
                    title: Some(p::TitleKey {
                        kind: p::TitleKind::Movie as i32,
                        id: 7,
                    }),
                    episode: None,
                })),
            }),
        }),
    )];
    let first_bytes = both(&mut typed, &mut proto, 1, proto_play);
    let first_out = out_from_bytes(&first_bytes).unwrap();
    let play_effect = first_out
        .effects
        .iter()
        .find(|effect| match &effect.body {
            Some(p::effect::Body::Http(http)) => http.path.as_deref() == Some("/v1/play"),
            _ => false,
        })
        .and_then(|effect| effect.id.clone())
        .expect("a /v1/play effect");

    let answer = pb::<PlayAnswer>(json!({
        "play_id": "p1",
        "attempts": [{
            "id": "a0",
            "url": "https://media.example/master.m3u8",
            "kind": "hls",
            "group": "g1",
            "headers": {},
            "verified": true,
            "key": {
                "system": "fair_play",
                "path": "/v1/play/p1/key",
                "certificate_path": "/v1/play/p1/key/cert",
            },
        }],
        "start_at_ms": 0,
        "dropped": 0,
        "more": false,
    }));
    let open_bytes = both(
        &mut typed,
        &mut proto,
        2,
        vec![event(
            &play_effect,
            p::event::Body::HttpDone(p::event::HttpDone {
                status: Some(200),
                headers: alloc_map(),
                body: Some(answer),
            }),
        )],
    );
    let open_out = out_from_bytes(&open_bytes).unwrap();
    let opened = open_out
        .effects
        .iter()
        .find_map(|effect| match &effect.body {
            Some(p::effect::Body::Player(player)) => match &player.command.as_ref()?.op {
                Some(p::driver_command::Op::Open(open)) => Some(open.clone()),
                _ => None,
            },
            _ => None,
        })
        .expect("an open command");
    assert_eq!(
        opened.key,
        Some(p::KeyDelivery {
            system: Some(p::KeySystem::FairPlay as i32),
            path: Some(String::from("/v1/play/p1/key")),
            headers: alloc_map(),
            certificate_path: Some(String::from("/v1/play/p1/key/cert")),
        })
    );
}
