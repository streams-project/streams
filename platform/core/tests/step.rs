//! The message boundary of the core.

use std::collections::BTreeMap;

use contract::Body;
use contract::account::{ProfileEntered, ProfileList, SignedIn};
use contract::core_msg::{
    CoreConfig, CoreIn, CoreInTag, CoreOut, EffectBody, Event, EventBody, HttpClass, SessionState,
    Target,
};
use contract::hello::Hello;
use contract::screen::ScreenName;
use contract::version::WireDate;
use contract_proto::contract as p;
use contract_proto::convert::ProtoWire as _;
use contract_proto::prost::Message as _;
use platform_core::proto::{in_to_bytes, out_from_bytes, step_proto};
use platform_core::{BadMessage, Core, Step as _, Wire};
use serde_json::{Value, json};

const CONFIG: &str = r#"{"app":"a","class":"web","contract":"2026-11-05","form":"desktop",
  "mode":"local","os":"o","seed":"00112233445566778899aabbccddeeff","type":"core_config",
  "version":"1.0.0"}"#;

fn config_with_seed(seed: &str) -> CoreConfig {
    serde_json::from_str(&CONFIG.replace("00112233445566778899aabbccddeeff", seed)).unwrap()
}

fn core() -> Core {
    let config: CoreConfig = serde_json::from_str(CONFIG).unwrap();
    let bytes = config.encode_proto().unwrap();
    Core::open_proto(&bytes).unwrap()
}

fn pb<T: platform_core::wire::Wired + serde::de::DeserializeOwned>(value: Value) -> Body {
    let typed: T = serde_json::from_value(value).unwrap();
    Wire::Proto.write(&typed).unwrap()
}

fn make_in(mono_ms: u64, events: Vec<Event>) -> CoreIn {
    CoreIn {
        contract: WireDate::current(),
        tag: CoreInTag::default(),
        now_ms: 1_793_836_800_000_u64 + mono_ms,
        mono_ms,
        events,
    }
}

fn step(core: &mut Core, mono_ms: u64, events: Vec<Event>) -> CoreOut {
    let bytes = make_in(mono_ms, events).encode_proto().unwrap();
    let out = step_proto(core, &bytes).unwrap();
    CoreOut::decode_proto(&out).unwrap()
}

fn ev(value: Value) -> Event {
    serde_json::from_value(value).unwrap()
}

fn http_done(id: &str, status: u32, body: Option<Body>) -> Event {
    Event {
        id: Some(id.to_string()),
        body: EventBody::HttpDone {
            status,
            headers: BTreeMap::new(),
            body,
        },
    }
}

fn secret_done(id: &str, value: Option<Body>) -> Event {
    Event {
        id: Some(id.to_string()),
        body: EventBody::SecretDone { value },
    }
}

fn http_paths(out: &CoreOut) -> Vec<String> {
    out.effects
        .iter()
        .filter_map(|effect| match &effect.body {
            EffectBody::Http { path, .. } => Some(path.clone()),
            _ => None,
        })
        .collect()
}

fn secret_names(out: &CoreOut) -> Vec<String> {
    out.effects
        .iter()
        .filter_map(|effect| match &effect.body {
            EffectBody::Secret { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

fn effect_id(out: &CoreOut, path: &str) -> String {
    out.effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Http { path: p, .. } if p == path => Some(effect.id.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no request for {path} in {out:?}"))
}

fn tokens(expires_in: u32) -> Body {
    pb::<SignedIn>(json!({
        "user_id": "u1",
        "email": "a@b.example",
        "access_token": "at",
        "refresh_token": "rt",
        "expires_in": expires_in,
    }))
}

fn profile(id: &str) -> Value {
    json!({"id": id, "name": "A", "kids": false, "main": true, "has_pin": false})
}

/// A core that answered no kept session and then signed in, with a token of this life in
/// seconds. The last step's output comes back with it.
fn member(expires_in: u32) -> (Core, CoreOut) {
    let mut core = core();
    let first = step(&mut core, 0, Vec::new());
    let kept = first.effects[1].id.clone();
    step(&mut core, 1, vec![secret_done(&kept, None)]);
    let out = step(
        &mut core,
        2,
        vec![ev(json!({
            "id": "s1", "type": "action",
            "action": {"action": "sign_in", "email": "a@b.example", "password": "x"}
        }))],
    );
    let sign_in = effect_id(&out, "/v1/auth/password");
    let out = step(
        &mut core,
        3,
        vec![http_done(&sign_in, 200, Some(tokens(expires_in)))],
    );
    (core, out)
}

#[test]
fn a_seed_must_be_at_least_32_hex_digits() {
    for bad in ["", "00ff", "zz112233445566778899aabbccddeeff"] {
        assert_eq!(
            Core::open(config_with_seed(bad)).err(),
            Some(BadMessage),
            "{bad}"
        );
    }
    assert_eq!(Core::open_proto(b"").err(), Some(BadMessage));
    assert_eq!(Core::open_proto(b"{}").err(), Some(BadMessage));
}

#[test]
fn the_first_step_asks_for_the_kept_secrets_and_hello_and_shows_a_wait() {
    let out = step(&mut core(), 0, Vec::new());
    assert_eq!(out.effects.len(), 4);
    assert!(matches!(
        &out.effects[0].body,
        EffectBody::Secret { name, .. } if name == "device"
    ));
    assert!(matches!(
        &out.effects[1].body,
        EffectBody::Secret { name, .. } if name == "session.pb"
    ));
    assert!(matches!(
        &out.effects[2].body,
        EffectBody::Http { path, class: HttpClass::Cacheable, .. } if path == "/v1/hello"
    ));
    assert!(matches!(&out.effects[3].body, EffectBody::Open { .. }));
    let view = out.view.as_ref().expect("view");
    assert_eq!(view.route.as_ref().map(|r| r.target), Some(Target::Wait));
    assert!(view.session.is_none());
}

#[test]
fn a_message_that_does_not_read_is_refused_and_changes_nothing() {
    let mut core = core();
    assert_eq!(step_proto(&mut core, b"not protobuf"), Err(BadMessage));
    assert_eq!(step_proto(&mut core, b""), Err(BadMessage));
    let out = step(&mut core, 0, Vec::new());
    assert_eq!(out.effects.len(), 4);
}

#[test]
fn an_unknown_event_is_answered_unsupported_and_an_unknown_action_too() {
    let mut core = core();
    step(&mut core, 0, Vec::new());
    // Unknown event body (field 90) and unknown action arm (field 90 inside Action).
    let mut unknown_event = p::Event {
        id: Some("x1".to_string()),
        body: None,
    }
    .encode_to_vec();
    unknown_event.extend_from_slice(&[0xd0, 0x05, 0x01]);

    let unknown_action = p::Event {
        id: Some("x2".to_string()),
        body: Some(p::event::Body::Action(p::event::ActionEvent {
            action: Some(p::Action { action: None }),
        })),
    }
    .encode_to_vec();

    let mut message = in_to_bytes(
        contract::version::WIRE_VERSION,
        1_793_836_800_001,
        1,
        Vec::new(),
    );
    for ev_bytes in [&unknown_event, &unknown_action] {
        message.push(0x22);
        message.push(u8::try_from(ev_bytes.len()).unwrap());
        message.extend_from_slice(ev_bytes);
    }
    let out = out_from_bytes(&step_proto(&mut core, &message).unwrap()).unwrap();
    assert_eq!(out.unsupported, ["x1", "x2"]);
}

#[test]
fn an_unknown_action_says_so_and_is_never_swallowed() {
    let mut core = core();
    step(&mut core, 0, Vec::new());
    let out = core.step(CoreIn {
        contract: WireDate::current(),
        tag: CoreInTag::default(),
        now_ms: 1_793_836_800_001,
        mono_ms: 1,
        events: vec![
            Event {
                id: Some(String::from("x1")),
                body: EventBody::Action {
                    action: contract::core_msg::Action::Unknown,
                },
            },
            Event {
                id: Some(String::from("x2")),
                body: EventBody::Action {
                    action: contract::core_msg::Action::NextSubtitleFile,
                },
            },
        ],
    });
    assert_eq!(out.unsupported, ["x1"]);
}

#[test]
fn c5_a_cancelled_hello_or_secret_never_leaves_the_core_waiting() {
    let mut core = core();
    let first = step(&mut core, 0, Vec::new());
    let session_id = first.effects[1].id.clone();
    let hello_id = first.effects[2].id.clone();
    let out = step(
        &mut core,
        1,
        vec![
            ev(json!({"id": session_id, "type": "cancelled"})),
            ev(json!({"id": hello_id, "type": "cancelled"})),
        ],
    );
    assert_eq!(
        out.view
            .as_ref()
            .and_then(|v| v.session.as_ref())
            .map(|s| s.state),
        Some(SessionState::SignedOut)
    );
    assert_eq!(out.next_wake_ms, Some(2_001));
}

#[test]
fn a_timer_fired_is_a_plain_wake_and_the_core_arms_no_timer_of_its_own() {
    let mut core = core();
    step(&mut core, 0, Vec::new());
    let out = step(
        &mut core,
        1,
        vec![ev(json!({"id": "e99", "type": "timer_fired"}))],
    );
    assert!(out.unsupported.is_empty());
    assert!(out.effects.is_empty());
}

#[test]
fn effect_ids_never_repeat_and_only_the_core_side_prefix_is_used() {
    let mut core = core();
    let mut ids = Vec::new();
    for mono_ms in 0..3 {
        let out = step(
            &mut core,
            mono_ms,
            vec![ev(json!({"type": "address", "address": "/nowhere"}))],
        );
        for effect in &out.effects {
            ids.push(effect.id.clone());
        }
    }
    let count = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), count);
    assert!(ids.iter().all(|id| id.starts_with('e')));
}

#[test]
fn step_takes_typed_messages_for_a_host_written_in_rust() {
    let mut core = core();
    let out = core.step(make_in(0, Vec::new()));
    assert_eq!(out.effects.len(), 4);
}

#[test]
fn c111_a_request_tells_the_host_a_60_s_deadline() {
    let out = step(&mut core(), 0, Vec::new());
    assert!(matches!(
        &out.effects[2].body,
        EffectBody::Http { path, deadline_ms: 60_000, .. } if path == "/v1/hello"
    ));
}

#[test]
fn c42_a_prepared_request_may_name_only_the_servers_own_routes() {
    let mut core = core();
    step(&mut core, 0, Vec::new());
    let out = step(
        &mut core,
        1,
        vec![
            ev(json!({
                "id": "r1", "type": "action",
                "action": {"action": "request", "method": "GET", "path": "/v2/changes"}
            })),
            ev(json!({
                "id": "r2", "type": "action",
                "action": {"action": "request", "method": "GET", "path": "http://host.example/v1/changes"}
            })),
        ],
    );
    assert!(
        http_paths(&out).is_empty(),
        "a path outside /v1/ never goes out: {out:?}"
    );
    let out = step(
        &mut core,
        2,
        vec![ev(json!({
            "id": "r3", "type": "action",
            "action": {"action": "request", "method": "GET", "path": "/v1/changes"}
        }))],
    );
    assert_eq!(http_paths(&out), ["/v1/changes"]);
    assert_eq!(out.effects[0].id, "r3");
}

/// A screen waits on the id it sent, so a 401 must not change it.
#[test]
fn c7_a_prepared_request_refused_with_401_goes_out_again_under_its_own_id() {
    let (mut core, _) = member(3_600);
    let approve = ev(json!({
        "id": "ask-1", "type": "action", "action": {
            "action": "request", "method": "POST", "path": "/v1/auth/device/approve",
            "body": r#"{"user_code":"BCDFGHJK"}"#,
        }
    }));
    let out = step(&mut core, 4, vec![approve]);
    assert_eq!(effect_id(&out, "/v1/auth/device/approve"), "ask-1");
    let out = step(&mut core, 5, vec![http_done("ask-1", 401, None)]);
    assert_eq!(http_paths(&out), ["/v1/auth/refresh"]);
    let refresh = effect_id(&out, "/v1/auth/refresh");
    let out = step(
        &mut core,
        6,
        vec![http_done(&refresh, 200, Some(tokens(3_600)))],
    );
    assert_eq!(effect_id(&out, "/v1/auth/device/approve"), "ask-1");
}

#[test]
fn c5_c71_a_cancelled_refresh_is_answered_so_the_request_waiting_on_it_goes_out() {
    // 60 s of life is inside the 120 s renewal margin, so the first request waits for a refresh
    let (mut core, out) = member(60);
    assert_eq!(http_paths(&out), ["/v1/auth/refresh"]);
    let refresh = effect_id(&out, "/v1/auth/refresh");
    let out = step(
        &mut core,
        4,
        vec![ev(json!({"id": refresh, "type": "cancelled"}))],
    );
    assert_eq!(
        http_paths(&out),
        ["/v1/profiles"],
        "a dropped refresh counts as no answer, so nothing waits for ever: {out:?}"
    );
}

#[test]
fn a_refresh_with_a_lost_answer_is_tried_again_inside_the_servers_reuse_window() {
    // the first try may have reached the server, which then keeps the token good for only 300 s
    let (mut core, out) = member(60);
    let mut refresh = effect_id(&out, "/v1/auth/refresh");
    let mut clock = 4;
    for wait in [5_000, 20_000, 60_000, 120_000] {
        let out = step(
            &mut core,
            clock,
            vec![ev(json!({"id": refresh, "type": "cancelled"}))],
        );
        assert_eq!(out.next_wake_ms, Some(clock + wait), "{out:?}");
        clock += wait;
        let out = step(&mut core, clock, Vec::new());
        refresh = effect_id(&out, "/v1/auth/refresh");
    }
    assert!(
        clock < 300_000,
        "every try fell inside the window, at {clock}"
    );
}

#[test]
fn c9_c103_after_sign_out_no_one_is_asked_who_is_watching() {
    let (mut core, out) = member(3_600);
    let list = effect_id(&out, "/v1/profiles");
    let profiles = pb::<ProfileList>(json!({"profiles": [profile("p1"), profile("p2")]}));
    step(&mut core, 4, vec![http_done(&list, 200, Some(profiles))]);
    let out = step(
        &mut core,
        5,
        vec![ev(json!({
            "id": "a1", "type": "action",
            "action": {"action": "enter_profile", "profile": "p1"}
        }))],
    );
    let enter = effect_id(&out, "/v1/profiles/p1/enter");
    let entered = pb::<ProfileEntered>(json!({"profile": profile("p1"), "home": "home"}));
    step(&mut core, 6, vec![http_done(&enter, 200, Some(entered))]);
    step(
        &mut core,
        7,
        vec![ev(json!({
            "id": "a2", "type": "action",
            "action": {"action": "sign_out", "everywhere": false}
        }))],
    );
    // 41 minutes away is past a desktop's limit, but the account went with the session
    let back = step(
        &mut core,
        7 + 41 * 60_000,
        vec![ev(json!({"type": "activity"}))],
    );
    assert!(
        back.view.as_ref().and_then(|v| v.gate.as_ref()).is_none(),
        "signed out, there is no profile to ask about: {back:?}"
    );
}

#[test]
fn the_sign_in_address_holds_when_hello_arrives_after_it() {
    let mut core = core();
    let first = step(&mut core, 0, Vec::new());
    let hello = effect_id(&first, "/v1/hello");
    let kept = first.effects[1].id.clone();
    step(&mut core, 1, vec![secret_done(&kept, None)]);
    let out = step(
        &mut core,
        2,
        vec![ev(json!({"type": "address", "address": "/login"}))],
    );
    assert_eq!(
        out.view
            .as_ref()
            .and_then(|v| v.route.as_ref())
            .map(|r| r.target),
        Some(Target::SignIn),
        "{out:?}"
    );
    let out = step(
        &mut core,
        3,
        vec![ev(
            json!({"id": hello, "type": "http_failed", "reason": "offline"}),
        )],
    );
    assert_ne!(
        out.view
            .as_ref()
            .and_then(|v| v.route.as_ref())
            .map(|r| r.target),
        Some(Target::Start),
        "{out:?}"
    );
}

#[test]
fn search_opens_with_no_page_to_read_so_it_never_lands_on_not_found() {
    let (mut core, _) = member(3_600);
    let out = step(
        &mut core,
        4,
        vec![ev(json!({
            "id": "a1", "type": "action",
            "action": {"action": "enter_profile", "profile": "p1"}
        }))],
    );
    let enter = effect_id(&out, "/v1/profiles/p1/enter");
    let entered = pb::<ProfileEntered>(json!({"profile": profile("p1"), "home": "home"}));
    step(&mut core, 5, vec![http_done(&enter, 200, Some(entered))]);
    let out = step(
        &mut core,
        6,
        vec![ev(json!({"type": "address", "address": "/search"}))],
    );
    assert_eq!(
        out.view
            .as_ref()
            .and_then(|v| v.route.as_ref())
            .and_then(|r| r.screen),
        Some(ScreenName::Search),
        "{out:?}"
    );
    assert!(
        !http_paths(&out)
            .iter()
            .any(|path| path.starts_with("/v1/screens/")),
        "{out:?}"
    );
}

#[test]
fn p35_a_title_waiting_in_the_address_survives_the_profile_pick() {
    let (mut core, out) = member(3_600);
    assert_eq!(
        out.view
            .as_ref()
            .and_then(|v| v.route.as_ref())
            .map(|r| r.target),
        Some(Target::Profiles)
    );
    step(
        &mut core,
        4,
        vec![ev(
            json!({"type": "address", "address": "/browse?title=tv:9"}),
        )],
    );
    let out = step(
        &mut core,
        5,
        vec![ev(json!({
            "id": "a1", "type": "action",
            "action": {"action": "enter_profile", "profile": "p1"}
        }))],
    );
    let enter = effect_id(&out, "/v1/profiles/p1/enter");
    let entered = pb::<ProfileEntered>(json!({"profile": profile("p1"), "home": "home"}));
    let out = step(&mut core, 6, vec![http_done(&enter, 200, Some(entered))]);
    let route = out.view.as_ref().unwrap().route.as_ref().unwrap();
    assert_eq!(route.target, Target::Home);
    assert_eq!(
        route.title.as_ref().map(ToString::to_string).as_deref(),
        Some("tv:9"),
        "{out:?}"
    );
}

#[test]
fn c131_an_address_waits_while_the_kept_session_is_unknown_even_with_hello_in_hand() {
    let hello: Hello = serde_json::from_str(include_str!(
        "../../contract/fixtures/2026-11-05/valid/Hello.basic.json"
    ))
    .unwrap();
    let hello_body = Wire::Proto.write(&hello).unwrap();
    let mut core = core();
    let first = step(&mut core, 0, Vec::new());
    let hello_id = first.effects[2].id.clone();
    let session_id = first.effects[1].id.clone();
    // a host answers hello first and the secret later
    let out = step(
        &mut core,
        1,
        vec![
            http_done(&hello_id, 200, Some(hello_body)),
            ev(json!({"type": "address", "address": "/browse/my-list"})),
        ],
    );
    assert!(
        out.view.as_ref().and_then(|v| v.route.as_ref()).is_none(),
        "{out:?}"
    );
    let out = step(&mut core, 2, vec![secret_done(&session_id, None)]);
    let route = out.view.as_ref().unwrap().route.as_ref().unwrap();
    assert_eq!(route.target, Target::SignIn);
    assert_eq!(route.next.as_deref(), Some("/browse/my-list"));
}

#[test]
fn h1_h106_c132_a_host_that_cannot_keep_a_secret_is_not_asked_again() {
    let mut core = core();
    let first = step(&mut core, 0, Vec::new());
    assert!(matches!(
        &first.effects[0].body,
        EffectBody::Secret { name, .. } if name == "device"
    ));
    let device = first.effects[0].id.clone();
    let out = step(
        &mut core,
        1,
        vec![ev(json!({"id": device, "type": "unsupported"}))],
    );
    assert!(
        secret_names(&out).is_empty(),
        "a host with no secret store is asked once, not for ever: {out:?}"
    );
    // the kept session answer cannot be written back either, and nothing waits on it
    let out = step(
        &mut core,
        2,
        vec![ev(json!({
            "id": "s9", "type": "action",
            "action": {"action": "sign_in", "email": "a@b.example", "password": "x"}
        }))],
    );
    let sign_in = effect_id(&out, "/v1/auth/password");
    let out = step(
        &mut core,
        3,
        vec![http_done(&sign_in, 200, Some(tokens(3_600)))],
    );
    assert!(secret_names(&out).is_empty(), "{out:?}");
    assert_eq!(
        out.view
            .as_ref()
            .and_then(|v| v.session.as_ref())
            .map(|s| s.state),
        Some(SessionState::SignedIn)
    );
}

#[test]
fn c117_h53_a_command_needs_a_profile_in_use() {
    let press = json!({
        "id": "c1", "type": "action",
        "action": {
            "action": "command",
            "command": {"command": "list", "title": "movie:7", "in_list": true}
        }
    });
    let (mut core, _) = member(3_600);
    let out = step(&mut core, 4, vec![ev(press.clone())]);
    assert!(
        http_paths(&out).is_empty(),
        "an op belongs to a profile, and none is in use: {out:?}"
    );
    let out = step(
        &mut core,
        5,
        vec![ev(json!({
            "id": "a1", "type": "action",
            "action": {"action": "enter_profile", "profile": "p1"}
        }))],
    );
    let enter = effect_id(&out, "/v1/profiles/p1/enter");
    let entered = pb::<ProfileEntered>(json!({"profile": profile("p1"), "home": "home"}));
    step(&mut core, 6, vec![http_done(&enter, 200, Some(entered))]);
    // with a profile in use the same press goes out
    let out = step(&mut core, 7, vec![ev(press)]);
    assert_eq!(http_paths(&out), ["/v1/commands"]);
}

#[test]
fn c74_c130_the_last_activity_is_written_at_most_every_30_s() {
    let (mut core, _) = member(3_600);
    // the first activity past 30 s writes the session, so time away survives a restart
    let out = step(&mut core, 40_000, vec![ev(json!({"type": "activity"}))]);
    assert_eq!(secret_names(&out), ["session.pb"], "{out:?}");
    // 10 s later nothing is written
    let out = step(&mut core, 50_000, vec![ev(json!({"type": "activity"}))]);
    assert!(
        secret_names(&out).is_empty(),
        "a write for every event would wear out the store: {out:?}"
    );
}

#[test]
fn c108_c131_a_hello_with_no_ttl_is_not_read_again_at_once() {
    let text = include_str!("../../contract/fixtures/2026-11-05/valid/Hello.basic.json");
    let mut hello: Hello = serde_json::from_str(text).unwrap();
    hello.ttl_s = 0;
    let hello_body = Wire::Proto.write(&hello).unwrap();
    let mut core = core();
    let first = step(&mut core, 0, Vec::new());
    let id = effect_id(&first, "/v1/hello");
    let out = step(&mut core, 1, vec![http_done(&id, 200, Some(hello_body))]);
    assert!(http_paths(&out).is_empty(), "{out:?}");
    assert_eq!(out.next_wake_ms, None, "nothing is armed: {out:?}");
    let out = step(&mut core, 2, Vec::new());
    assert!(
        http_paths(&out).is_empty(),
        "a ttl of 0 is no reason to ask again at once: {out:?}"
    );
}

#[test]
fn accounts_off_lands_straight_on_home_and_ignores_visitor_401_without_kicking_to_sign_in() {
    let text = include_str!("../../contract/fixtures/2026-11-05/valid/Hello.basic.json");
    let mut hello: Hello = serde_json::from_str(text).unwrap();
    hello.features.accounts_required = false;
    let hello_body = Wire::Proto.write(&hello).unwrap();

    let mut core = core();
    let first = step(&mut core, 0, Vec::new());
    assert_eq!(
        first
            .view
            .as_ref()
            .and_then(|v| v.route.as_ref())
            .map(|r| r.target),
        Some(Target::Wait),
        "first step starts in Wait: {first:?}"
    );
    let hello_id = effect_id(&first, "/v1/hello");
    // Answer the startup secret reads as empty (signed out) before /v1/hello returns.
    let secret_answers: Vec<_> = first
        .effects
        .iter()
        .filter_map(|effect| match &effect.body {
            EffectBody::Secret { .. } => Some(ev(json!({
                "id": effect.id,
                "type": "secret_done",
                "ok": true,
                "value": null
            }))),
            _ => None,
        })
        .collect();
    let after_secrets = step(&mut core, 1, secret_answers);
    assert_ne!(
        after_secrets
            .view
            .as_ref()
            .and_then(|v| v.route.as_ref())
            .map(|r| r.target),
        Some(Target::Start),
        "must not flash Door before knowing accounts_required: {after_secrets:?}"
    );
    // Open `/` before /v1/hello answers: stays in Wait, never flashes Door.
    let before_hello = step(
        &mut core,
        2,
        vec![ev(json!({"type": "address", "address": "/"}))],
    );
    assert_ne!(
        before_hello
            .view
            .as_ref()
            .and_then(|v| v.route.as_ref())
            .map(|r| r.target),
        Some(Target::Start),
        "must not flash Door before knowing accounts_required: {before_hello:?}"
    );

    // Once /v1/hello reports accounts_required = false, `/` settles straight to Home.
    let settled = step(
        &mut core,
        3,
        vec![http_done(&hello_id, 200, Some(hello_body))],
    );
    assert_eq!(
        settled
            .view
            .as_ref()
            .and_then(|v| v.route.as_ref())
            .map(|r| r.target),
        Some(Target::Home),
        "accounts_required = false must land straight on Home, never Door: {settled:?}"
    );

    // An optimistic surface probe to a signed-in-only route (e.g. /v1/profiles/me/settings)
    // returning 401 while signed out in accounts-off mode must NOT kick the viewer to SignIn.
    let probe = step(
        &mut core,
        4,
        vec![ev(json!({
            "id": "a-settings",
            "type": "action",
            "action": {
                "action": "request",
                "method": "GET",
                "path": "/v1/profiles/me/settings"
            }
        }))],
    );
    let settings_id = effect_id(&probe, "/v1/profiles/me/settings");
    let after_401 = step(&mut core, 5, vec![http_done(&settings_id, 401, None)]);
    assert_ne!(
        after_401
            .view
            .as_ref()
            .and_then(|v| v.route.as_ref())
            .map(|r| r.target),
        Some(Target::SignIn),
        "visitor 401 on optional settings probe must never kick to SignIn: {after_401:?}"
    );

    // Navigating to a TV series in accounts-off mode must request /v1/titles/tv/{id}
    // (which includes seasons/episodes for visitors) instead of /v1/public/titles/tv/{id}.
    let open_series = step(
        &mut core,
        6,
        vec![ev(json!({"type": "address", "address": "/title/tv-117"}))],
    );
    let paths: Vec<&str> = open_series
        .effects
        .iter()
        .filter_map(|e| match &e.body {
            EffectBody::Http { path, .. } => Some(path.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        paths.contains(&"/v1/titles/tv/117"),
        "accounts-off title route must fetch /v1/titles/tv/117 so series keep seasons; got {paths:?}"
    );
    assert!(
        !paths.contains(&"/v1/public/titles/tv/117"),
        "accounts-off title route must not fall back to seasonless /v1/public/titles; got {paths:?}"
    );
}

/// A member inside profile `p1`.
fn inside_p1() -> Core {
    let (mut core, _) = member(3_600);
    let out = step(&mut core, 4, vec![enter("p1")]);
    let id = effect_id(&out, "/v1/profiles/p1/enter");
    step(&mut core, 5, vec![entered(&id, "p1")]);
    core
}

fn enter(profile: &str) -> Event {
    ev(json!({
        "id": "enter", "type": "action", "action": {"action": "enter_profile", "profile": profile}
    }))
}

fn entered(id: &str, name: &str) -> Event {
    let body = pb::<ProfileEntered>(json!({"profile": profile(name), "home": "home"}));
    http_done(id, 200, Some(body))
}

/// A batch as the layer around the core sends it.
fn batch(id: &str) -> Event {
    ev(json!({
        "id": id, "type": "action",
        "action": {"action": "request", "method": "POST", "path": "/v1/commands", "body": "x"}
    }))
}

fn sent(out: &CoreOut, wanted: &str) -> usize {
    http_paths(out)
        .iter()
        .filter(|path| *path == wanted)
        .count()
}

const COMMANDS: &str = "/v1/commands";
const ENTER_P2: &str = "/v1/profiles/p2/enter";

#[test]
fn a_profile_is_left_only_when_the_server_has_answered_its_commands() {
    // The batch names no profile: the server writes it to whichever one the session is in.
    let mut core = inside_p1();
    let out = step(&mut core, 6, vec![batch("b1"), enter("p2")]);
    assert_eq!(sent(&out, COMMANDS), 1);
    assert_eq!(sent(&out, ENTER_P2), 0, "both on their way at once");
    let out = step(&mut core, 7, vec![http_done("b1", 200, None)]);
    assert_eq!(sent(&out, ENTER_P2), 1);

    // No answer, or a cancelled one, does not keep the viewer here.
    for body in [
        EventBody::HttpFailed {
            reason: contract::core_msg::NoAnswerReason::Offline,
        },
        EventBody::Cancelled,
    ] {
        let mut core = inside_p1();
        step(&mut core, 6, vec![batch("b1"), enter("p2")]);
        let id = Some(String::from("b1"));
        let out = step(&mut core, 7, vec![Event { id, body }]);
        assert_eq!(sent(&out, ENTER_P2), 1);
    }
}

#[test]
fn a_batch_waiting_for_a_new_token_goes_before_the_switch_too() {
    let mut core = inside_p1();
    step(&mut core, 6, vec![batch("b1")]);
    let out = step(&mut core, 7, vec![http_done("b1", 401, None)]);
    let refresh = effect_id(&out, "/v1/auth/refresh");
    let out = step(&mut core, 8, vec![enter("p2")]);
    assert_eq!(sent(&out, ENTER_P2), 0);
    let renewed = http_done(&refresh, 200, Some(tokens(3_600)));
    let out = step(&mut core, 9, vec![renewed]);
    assert_eq!((sent(&out, COMMANDS), sent(&out, ENTER_P2)), (1, 0));
    let out = step(&mut core, 10, vec![http_done("b1", 200, None)]);
    assert_eq!(sent(&out, ENTER_P2), 1);
}

#[test]
fn a_batch_made_during_the_switch_goes_only_if_the_profile_stays() {
    // Refused, so the viewer is still in the profile the batch is about.
    let mut core = inside_p1();
    let out = step(&mut core, 6, vec![enter("p2")]);
    let id = effect_id(&out, ENTER_P2);
    let out = step(&mut core, 7, vec![batch("b1")]);
    assert_eq!(sent(&out, COMMANDS), 0);
    let out = step(&mut core, 8, vec![http_done(&id, 403, None)]);
    assert_eq!(effect_id(&out, COMMANDS), "b1");

    // Let in: the batch is about somebody else now, and a new token does not send it either.
    let mut core = inside_p1();
    let out = step(&mut core, 6, vec![enter("p2")]);
    let id = effect_id(&out, ENTER_P2);
    step(&mut core, 7, vec![batch("b1")]);
    let out = step(&mut core, 8, vec![entered(&id, "p2")]);
    assert_eq!(sent(&out, COMMANDS), 0);
    let out = step(&mut core, 9, vec![batch("b2")]);
    assert_eq!(effect_id(&out, COMMANDS), "b2");
    let out = step(&mut core, 10, vec![http_done("b2", 401, None)]);
    let refresh = effect_id(&out, "/v1/auth/refresh");
    let renewed = http_done(&refresh, 200, Some(tokens(3_600)));
    let out = step(&mut core, 11, vec![renewed]);
    assert_eq!(sent(&out, COMMANDS), 1, "only the batch of this profile");
}

#[test]
fn a_switch_that_waits_for_a_new_token_still_goes_before_the_batch_made_during_it() {
    let begun = || {
        let mut core = inside_p1();
        let out = step(&mut core, 6, vec![enter("p2")]);
        let id = effect_id(&out, ENTER_P2);
        step(&mut core, 7, vec![batch("b1")]);
        let out = step(&mut core, 8, vec![http_done(&id, 401, None)]);
        (core, id, effect_id(&out, "/v1/auth/refresh"))
    };
    let (mut core, id, refresh) = begun();
    let renewed = http_done(&refresh, 200, Some(tokens(3_600)));
    let out = step(&mut core, 9, vec![renewed]);
    assert_eq!((sent(&out, COMMANDS), sent(&out, ENTER_P2)), (0, 1));
    let out = step(&mut core, 10, vec![entered(&id, "p2")]);
    assert_eq!(sent(&out, COMMANDS), 0);

    // With no new token the switch waits on, and the batch behind it.
    let (mut core, _, refresh) = begun();
    let out = step(&mut core, 9, vec![http_done(&refresh, 503, None)]);
    assert_eq!((sent(&out, COMMANDS), sent(&out, ENTER_P2)), (0, 0));
}

#[test]
fn signing_out_forgets_a_switch_that_was_waiting() {
    let mut core = inside_p1();
    step(&mut core, 6, vec![batch("b1"), enter("p2")]);
    let leave = json!({"type": "action", "action": {"action": "sign_out", "everywhere": false}});
    step(&mut core, 7, vec![ev(leave)]);
    let out = step(&mut core, 8, vec![http_done("b1", 200, None)]);
    assert_eq!(sent(&out, ENTER_P2), 0);
}

#[test]
fn a_renewal_answered_after_sign_out_does_not_sign_in_again() {
    let mut core = inside_p1();
    step(&mut core, 6, vec![batch("b1")]);
    let out = step(&mut core, 7, vec![http_done("b1", 401, None)]);
    let refresh = effect_id(&out, "/v1/auth/refresh");
    let leave = json!({"type": "action", "action": {"action": "sign_out", "everywhere": false}});
    step(&mut core, 8, vec![ev(leave)]);
    let late = http_done(&refresh, 200, Some(tokens(3_600)));
    let out = step(&mut core, 9, vec![late]);
    assert!(out.effects.is_empty(), "kept or used: {:?}", out.effects);
    assert!(out.view.and_then(|view| view.session).is_none());
}

#[test]
fn of_two_picks_in_a_row_the_last_one_wins_and_neither_overtakes_a_batch() {
    const ENTER_P3: &str = "/v1/profiles/p3/enter";
    let mut core = inside_p1();
    let out = step(&mut core, 6, vec![batch("b1"), enter("p2"), enter("p3")]);
    assert_eq!((sent(&out, ENTER_P2), sent(&out, ENTER_P3)), (0, 0));
    let out = step(&mut core, 7, vec![http_done("b1", 200, None)]);
    assert_eq!((sent(&out, ENTER_P2), sent(&out, ENTER_P3)), (0, 1));

    // The first is already on its way, so the second waits for its answer.
    let mut core = inside_p1();
    let out = step(&mut core, 6, vec![enter("p2")]);
    let first = effect_id(&out, ENTER_P2);
    let out = step(&mut core, 7, vec![enter("p3")]);
    assert_eq!(sent(&out, ENTER_P3), 0);
    let out = step(&mut core, 8, vec![entered(&first, "p2")]);
    assert_eq!(sent(&out, ENTER_P3), 1);
}

/// What a request says of the profile it is meant for.
fn meant<'a>(out: &'a CoreOut, wanted: &str) -> Vec<Option<&'a str>> {
    let of = |effect: &'a contract::core_msg::Effect| match &effect.body {
        EffectBody::Http { path, headers, .. } if path == wanted => Some(
            headers
                .get(contract::api::PROFILE_HEADER)
                .map(String::as_str),
        ),
        _ => None,
    };
    out.effects.iter().filter_map(of).collect()
}

const PROFILES: &str = "/v1/profiles";
const NAV: &str = "/v1/nav";

/// The server says this request was for another profile than the session is in.
fn another_profile(id: &str) -> Event {
    let error = pb::<contract::error::ErrorBody>(json!({
        "code": "conflict", "label": "error.try_again", "build": "b"
    }));
    http_done(id, 409, Some(error))
}

/// The list of profiles, with the one the server has the session in.
fn list_in(id: &str, active: Option<&str>) -> Event {
    let mut list = json!({"profiles": [profile("p1"), profile("p2")]});
    if let Some(active) = active {
        list["active"] = json!(active);
    }
    http_done(id, 200, Some(pb::<ProfileList>(list)))
}

fn in_profile(out: &CoreOut) -> Option<String> {
    let session = out.view.as_ref()?.session.as_ref()?;
    session.profile.clone()
}

#[test]
fn a_request_names_the_profile_it_was_made_for() {
    let mut core = inside_p1();
    let account = ev(json!({"id": "a", "type": "action",
        "action": {"action": "request", "method": "GET", "path": PROFILES}}));
    let out = step(&mut core, 6, vec![batch("b1"), account]);
    assert_eq!(meant(&out, COMMANDS), [Some("p1")]);
    assert_eq!(meant(&out, PROFILES), [None], "about the account");

    // Sent again with a new token, it still says the same.
    let out = step(&mut core, 7, vec![http_done("b1", 401, None)]);
    let refresh = effect_id(&out, "/v1/auth/refresh");
    let renewed = http_done(&refresh, 200, Some(tokens(3_600)));
    let out = step(&mut core, 8, vec![renewed]);
    assert_eq!(meant(&out, COMMANDS), [Some("p1")]);
}

#[test]
fn a_switch_with_no_clear_answer_is_asked_about_before_a_batch_goes() {
    let lost = [
        EventBody::HttpFailed {
            reason: contract::core_msg::NoAnswerReason::Timeout,
        },
        EventBody::Cancelled,
        EventBody::HttpDone {
            status: 503,
            headers: BTreeMap::new(),
            body: None,
        },
    ];
    for (body, active, sent_after) in lost
        .into_iter()
        .flat_map(|body| [(body.clone(), "p2", 0), (body, "p1", 1)])
    {
        let mut core = inside_p1();
        let out = step(&mut core, 6, vec![enter("p2")]);
        let id = Some(effect_id(&out, ENTER_P2));
        step(&mut core, 7, vec![batch("b1")]);
        let out = step(&mut core, 8, vec![Event { id, body }]);
        assert_eq!((sent(&out, COMMANDS), sent(&out, PROFILES)), (0, 1));
        let asked = effect_id(&out, PROFILES);
        let out = step(&mut core, 9, vec![list_in(&asked, Some(active))]);
        assert_eq!(sent(&out, COMMANDS), sent_after, "in {active}");
        if active == "p2" {
            assert_eq!(in_profile(&out).as_deref(), Some("p2"));
            assert_eq!(meant(&out, "/v1/screens/home"), [Some("p2")]);
        }
    }

    // A server that does not say leaves things as they were. One with no answer is asked again, and
    // until then nobody knows whose list the batch would change.
    for unanswered in [false, true] {
        let mut core = inside_p1();
        let out = step(&mut core, 6, vec![enter("p2")]);
        let id = effect_id(&out, ENTER_P2);
        step(&mut core, 7, vec![batch("b1")]);
        let out = step(&mut core, 8, vec![http_done(&id, 503, None)]);
        let mut asked = effect_id(&out, PROFILES);
        if unanswered {
            let out = step(&mut core, 9, vec![http_done(&asked, 503, None)]);
            assert_eq!(sent(&out, COMMANDS), 0);
            asked = effect_id(&step(&mut core, 2_009, Vec::new()), PROFILES);
        }
        let out = step(&mut core, 2_010, vec![list_in(&asked, None)]);
        assert_eq!(effect_id(&out, COMMANDS), "b1");
    }
}

#[test]
fn a_session_found_in_another_profile_is_followed_there() {
    // Entered from outside the core, as a PIN panel that asks the server itself does.
    let mut core = inside_p1();
    step(&mut core, 6, vec![batch("b1")]);
    let out = step(&mut core, 7, vec![another_profile("b1")]);
    assert_eq!(http_paths(&out), [PROFILES], "asked once, and nothing else");
    let asked = effect_id(&out, PROFILES);
    let out = step(&mut core, 8, vec![list_in(&asked, Some("p2"))]);
    assert_eq!(in_profile(&out).as_deref(), Some("p2"));

    // An answer about the profile that was left is late, and nothing to follow.
    let mut core = inside_p1();
    let out = step(
        &mut core,
        6,
        vec![ev(json!({"type": "address", "address": "/browse"}))],
    );
    let page = effect_id(&out, "/v1/screens/home");
    let out = step(&mut core, 7, vec![enter("p2")]);
    let id = effect_id(&out, ENTER_P2);
    step(&mut core, 8, vec![entered(&id, "p2")]);
    let out = step(&mut core, 9, vec![another_profile(&page)]);
    assert_eq!(http_paths(&out), [""; 0]);
    assert!(out.view.is_none(), "{:?}", out.view);
}

#[test]
fn a_page_for_another_profile_shows_no_trouble_and_the_right_one_loads() {
    let mut core = inside_p1();
    let out = step(
        &mut core,
        6,
        vec![ev(json!({"type": "address", "address": "/browse"}))],
    );
    let page = effect_id(&out, "/v1/screens/home");
    let out = step(&mut core, 7, vec![another_profile(&page)]);
    assert!(out.view.is_none(), "{:?}", out.view);
    let notice = |effect: &contract::core_msg::Effect| {
        matches!(
            &effect.body,
            EffectBody::View {
                notice: Some(_),
                ..
            }
        )
    };
    assert!(!out.effects.iter().any(notice), "{:?}", out.effects);
    let asked = effect_id(&out, PROFILES);
    let out = step(&mut core, 8, vec![list_in(&asked, Some("p2"))]);
    assert_eq!(meant(&out, "/v1/screens/home"), [Some("p2")]);
    assert_eq!(meant(&out, NAV), [Some("p2")]);
}

#[test]
fn a_press_made_during_a_switch_is_handed_on_and_not_held_back() {
    // Whoever is around the core keeps it for the profile it was made in.
    let mut core = inside_p1();
    step(&mut core, 6, vec![enter("p2")]);
    let press = json!({"id": "c1", "type": "action", "action": {"action": "command",
        "command": {"command": "list", "title": "movie:7", "in_list": true}}});
    let out = step(&mut core, 7, vec![ev(press)]);
    assert_eq!(meant(&out, COMMANDS), [Some("p1")]);
    let scope = out.effects.iter().find_map(|effect| match &effect.body {
        EffectBody::Http { scope, .. } => scope.clone(),
        _ => None,
    });
    assert_eq!(scope.as_deref(), Some("u1/p1"));
}

/// What the viewer is told in this step.
fn told(out: &CoreOut) -> Vec<String> {
    let of = |effect: &contract::core_msg::Effect| match &effect.body {
        EffectBody::View {
            notice: Some(notice),
            ..
        } => Some(notice.label.clone()),
        _ => None,
    };
    out.effects.iter().filter_map(of).collect()
}

fn press(command: &Value) -> Event {
    ev(json!({"id": "c1", "type": "action", "action": {"action": "command", "command": command}}))
}

fn add_to_list() -> Value {
    json!({"command": "list", "title": "movie:7", "in_list": true})
}

/// A switch to `p2` on its way, and a renewal too. Gives the ids of both.
fn switching_with_a_renewal() -> (Core, String, String) {
    let mut core = inside_p1();
    let out = step(&mut core, 6, vec![batch("b1")]);
    assert_eq!(sent(&out, COMMANDS), 1);
    let out = step(&mut core, 7, vec![http_done("b1", 200, None), enter("p2")]);
    let switch = effect_id(&out, ENTER_P2);
    let read = ev(json!({"id": "r1", "type": "action",
        "action": {"action": "request", "method": "GET", "path": "/v1/changes"}}));
    step(&mut core, 8, vec![read]);
    let out = step(&mut core, 9, vec![http_done("r1", 401, None)]);
    let refresh = effect_id(&out, "/v1/auth/refresh");
    (core, switch, refresh)
}

#[test]
fn a_press_made_during_a_switch_and_a_renewal_waits_for_neither() {
    // Waiting here for the token, it would be forgotten with the profile. Around a core with a
    // queue it is kept as soon as it is handed on.
    let (mut core, _, _) = switching_with_a_renewal();
    let out = step(&mut core, 10, vec![press(&add_to_list())]);
    assert_eq!(meant(&out, COMMANDS), [Some("p1")]);
    // A batch of that queue still waits for the token and for the switch.
    let out = step(&mut core, 11, vec![batch("b2")]);
    assert_eq!(sent(&out, COMMANDS), 0);
}

#[test]
fn a_press_that_did_nothing_says_so() {
    let no_answer = EventBody::HttpFailed {
        reason: contract::core_msg::NoAnswerReason::Offline,
    };
    let refused = |out: &CoreOut| {
        let id = effect_id(out, COMMANDS);
        let body = no_answer.clone();
        [another_profile(&id), Event { id: Some(id), body }]
    };
    for (event, label) in ["error.try_again", "problem-offline"].iter().enumerate() {
        // While the switch is on its way, and after it.
        for after in [false, true] {
            let mut core = inside_p1();
            let out = step(&mut core, 6, vec![enter("p2")]);
            let id = effect_id(&out, ENTER_P2);
            let out = step(&mut core, 7, vec![press(&add_to_list())]);
            let answer = refused(&out)[event].clone();
            if after {
                step(&mut core, 8, vec![entered(&id, "p2")]);
            }
            let out = step(&mut core, 9, vec![answer]);
            assert_eq!(told(&out), [*label], "after the switch: {after}");
        }
    }

    // Refused for its token, it waits for a new one, and the switch comes first.
    let (mut core, switch, _) = switching_with_a_renewal();
    let out = step(&mut core, 10, vec![press(&add_to_list())]);
    let id = effect_id(&out, COMMANDS);
    let out = step(&mut core, 11, vec![http_done(&id, 401, None)]);
    assert_eq!(told(&out), [""; 0], "it may still work");
    let out = step(&mut core, 12, vec![entered(&switch, "p2")]);
    assert_eq!(told(&out), ["problem-failed"]);

    // What the viewer did not ask for is nothing to tell them of.
    let unasked = json!({"command": "feedback", "title": "movie:7", "event": "click"});
    let mut core = inside_p1();
    let out = step(&mut core, 6, vec![press(&unasked)]);
    let out = step(&mut core, 7, vec![refused(&out)[1].clone()]);
    assert_eq!(told(&out), [""; 0]);
}

/// Inside `p1` with the list asked for at sign in still unanswered, and a page refused because the
/// session is in another profile. Gives the ids of that list and of the question.
fn two_lists_asked() -> (Core, String, String) {
    let (mut core, out) = member(3_600);
    let first = effect_id(&out, PROFILES);
    let out = step(&mut core, 4, vec![enter("p1")]);
    let id = effect_id(&out, "/v1/profiles/p1/enter");
    step(&mut core, 5, vec![entered(&id, "p1"), batch("b1")]);
    let out = step(&mut core, 6, vec![another_profile("b1")]);
    let asked = effect_id(&out, PROFILES);
    (core, first, asked)
}

#[test]
fn only_the_answer_to_the_question_says_which_profile_is_in_use() {
    // The older list comes first, and the question is still open.
    for older in [list_in("", Some("p1")), http_done("", 503, None)] {
        let (mut core, first, asked) = two_lists_asked();
        let older = Event {
            id: Some(first),
            ..older
        };
        let out = step(&mut core, 7, vec![older]);
        assert_eq!(in_profile(&out), None, "{:?}", out.view);
        let out = step(&mut core, 8, vec![list_in(&asked, Some("p2"))]);
        assert_eq!(in_profile(&out).as_deref(), Some("p2"));
    }
    // It comes last, and is only a list for the picker.
    let (mut core, first, asked) = two_lists_asked();
    step(&mut core, 7, vec![list_in(&asked, Some("p2"))]);
    let out = step(&mut core, 8, vec![list_in(&first, Some("p1"))]);
    assert!(
        out.view
            .as_ref()
            .is_some_and(|view| view.profiles.is_some())
    );
    assert_eq!(in_profile(&out), None, "{:?}", out.view);
    let out = step(&mut core, 9, vec![batch("b2")]);
    assert_eq!(meant(&out, COMMANDS), [Some("p2")]);
}

#[test]
fn a_new_sign_in_ends_what_was_asked_of_the_session_before() {
    for user in ["u1", "u2"] {
        let mut core = inside_p1();
        step(&mut core, 6, vec![batch("b1")]);
        let out = step(&mut core, 7, vec![another_profile("b1")]);
        let asked = effect_id(&out, PROFILES);
        let again = ev(
            json!({"id": "s2", "type": "action", "action": {"action": "sign_in",
            "email": "c@d.example", "password": "x"}}),
        );
        let out = step(&mut core, 8, vec![again]);
        let sign_in = effect_id(&out, "/v1/auth/password");
        let tokens = pb::<SignedIn>(json!({"user_id": user, "email": "c@d.example",
            "access_token": "at2", "refresh_token": "rt2", "expires_in": 3_600}));
        step(&mut core, 9, vec![http_done(&sign_in, 200, Some(tokens))]);
        let out = step(&mut core, 10, vec![list_in(&asked, Some("p2"))]);
        assert!(out.view.is_none(), "{user}: {:?}", out.view);
        assert_eq!(out.effects.len(), 0, "{user}: {:?}", out.effects);

        // The same for a switch the session before had asked for.
        let mut core = inside_p1();
        let out = step(&mut core, 6, vec![enter("p2")]);
        let switch = effect_id(&out, ENTER_P2);
        let again = ev(
            json!({"id": "s2", "type": "action", "action": {"action": "sign_in",
            "email": "c@d.example", "password": "x"}}),
        );
        let out = step(&mut core, 8, vec![again]);
        let sign_in = effect_id(&out, "/v1/auth/password");
        let tokens = pb::<SignedIn>(json!({"user_id": user, "email": "c@d.example",
            "access_token": "at2", "refresh_token": "rt2", "expires_in": 3_600}));
        step(&mut core, 9, vec![http_done(&sign_in, 200, Some(tokens))]);
        let out = step(&mut core, 10, vec![entered(&switch, "p2")]);
        assert_eq!(in_profile(&out), None, "{user}: {:?}", out.view);
    }
}

#[test]
fn nothing_of_one_account_plays_on_into_another() {
    let mut core = inside_p1();
    let film = ev(json!({"id": "a1", "type": "action",
        "action": {"action": "play", "title": "movie:7"}}));
    let out = step(&mut core, 6, vec![film]);
    let play = effect_id(&out, "/v1/play");
    let again = ev(
        json!({"id": "s2", "type": "action", "action": {"action": "sign_in",
        "email": "c@d.example", "password": "x"}}),
    );
    let out = step(&mut core, 8, vec![again]);
    let sign_in = effect_id(&out, "/v1/auth/password");
    let tokens = pb::<SignedIn>(json!({"user_id": "u2", "email": "c@d.example",
        "access_token": "at2", "refresh_token": "rt2", "expires_in": 3_600}));
    step(&mut core, 9, vec![http_done(&sign_in, 200, Some(tokens))]);
    let answer = pb::<contract::play::PlayAnswer>(json!({"play_id": "x1", "start_at_ms": 0,
        "dropped": 0, "more": false, "attempts": [{"id": "one", "url": "https://m.example/a.mp4",
        "kind": "hls", "group": "g1", "headers": {}, "verified": true}]}));
    let out = step(&mut core, 10, vec![http_done(&play, 200, Some(answer))]);
    assert_eq!(out.effects.len(), 0, "{:?}", out.effects);
}

/// What the question can come back with and say nothing.
fn no_word() -> [EventBody; 4] {
    let done = |status, body| EventBody::HttpDone {
        status,
        headers: BTreeMap::new(),
        body,
    };
    [
        done(503, None),
        done(200, Some(Body::from("not a list"))),
        EventBody::Cancelled,
        EventBody::HttpFailed {
            reason: contract::core_msg::NoAnswerReason::Timeout,
        },
    ]
}

#[test]
fn the_question_is_asked_again_until_it_is_answered() {
    for body in no_word() {
        let mut core = inside_p1();
        step(&mut core, 6, vec![batch("b1")]);
        let out = step(&mut core, 7, vec![another_profile("b1")]);
        let mut asked = effect_id(&out, PROFILES);
        let mut clock = 7;
        for wait in [2_000, 4_000, 8_000, 16_000, 32_000, 60_000, 60_000] {
            let id = Some(asked);
            let body = body.clone();
            let out = step(&mut core, clock, vec![Event { id, body }]);
            assert_eq!(http_paths(&out), [""; 0], "not at once");
            assert!(out.next_wake_ms.is_some_and(|at| at <= clock + wait));
            assert_eq!(
                sent(&step(&mut core, clock + wait - 1, Vec::new()), PROFILES),
                0
            );
            clock += wait;
            asked = effect_id(&step(&mut core, clock, Vec::new()), PROFILES);
        }
        let out = step(&mut core, clock + 1, vec![list_in(&asked, Some("p2"))]);
        assert_eq!(in_profile(&out).as_deref(), Some("p2"));
        let out = step(&mut core, clock + 60_000, Vec::new());
        assert_eq!(sent(&out, PROFILES), 0, "it is known now");
    }
}

#[test]
fn a_switch_answered_with_something_unreadable_is_asked_about() {
    let mut core = inside_p1();
    let out = step(&mut core, 6, vec![enter("p2")]);
    let id = effect_id(&out, ENTER_P2);
    let out = step(
        &mut core,
        7,
        vec![http_done(&id, 200, Some(Body::from("odd")))],
    );
    let asked = effect_id(&out, PROFILES);
    let out = step(&mut core, 8, vec![list_in(&asked, Some("p2"))]);
    assert_eq!(in_profile(&out).as_deref(), Some("p2"));
}

#[test]
fn a_pick_does_not_wait_for_a_question_nobody_answers() {
    let mut core = inside_p1();
    step(&mut core, 6, vec![batch("b1")]);
    let out = step(&mut core, 7, vec![another_profile("b1")]);
    let asked = effect_id(&out, PROFILES);
    step(
        &mut core,
        8,
        vec![batch("b2"), http_done(&asked, 503, None)],
    );
    let out = step(&mut core, 9, vec![enter("p2")]);
    let id = effect_id(&out, ENTER_P2);
    assert_eq!(sent(&out, COMMANDS), 0, "it is not known to be about p1");
    // While the switch is on its way nothing is asked, and its answer is the word.
    let out = step(&mut core, 5_000, Vec::new());
    assert_eq!(http_paths(&out), [""; 0]);
    assert!(out.next_wake_ms.is_none_or(|at| at > 5_000), "{out:?}");
    step(&mut core, 5_001, vec![entered(&id, "p2")]);
    let out = step(&mut core, 90_000, vec![batch("b3")]);
    assert_eq!(
        (sent(&out, PROFILES), meant(&out, COMMANDS)),
        (0, vec![Some("p2")])
    );
}

#[test]
fn a_question_answered_with_the_same_profile_says_so() {
    // The layer around the core sends its refused batch again when it hears this.
    let mut core = inside_p1();
    step(&mut core, 6, vec![batch("b1")]);
    let out = step(&mut core, 7, vec![another_profile("b1")]);
    let asked = effect_id(&out, PROFILES);
    let out = step(&mut core, 8, vec![list_in(&asked, Some("p1"))]);
    assert_eq!(in_profile(&out).as_deref(), Some("p1"));
    assert_eq!(http_paths(&out), [""; 0], "and nothing is loaded for it");
}

const AWAY: u64 = 41 * 60_000;

/// What the picker after time away is told in this step.
fn picker(out: &CoreOut) -> Option<bool> {
    Some(out.view.as_ref()?.gate.as_ref()?.ask)
}

/// Inside `p1` with both profiles known, and a question on its way.
fn asked_in_p1() -> (Core, String) {
    let (mut core, first, asked) = two_lists_asked();
    step(&mut core, 7, vec![list_in(&first, None)]);
    (core, asked)
}

fn opens(out: &CoreOut) -> usize {
    let is = |effect: &&contract::core_msg::Effect| matches!(effect.body, EffectBody::Open { .. });
    out.effects.iter().filter(is).count()
}

#[test]
fn a_picker_that_waits_is_opened_only_by_an_entry_here() {
    // It asks before the answer, or as the answer comes after a long sleep.
    for asks_first in [true, false] {
        let (mut core, asked) = asked_in_p1();
        if asks_first {
            let out = step(&mut core, AWAY, vec![ev(json!({"type": "activity"}))]);
            assert_eq!(picker(&out), Some(true));
        }
        let out = step(&mut core, AWAY + 1, vec![list_in(&asked, Some("p2"))]);
        assert_eq!(picker(&out), (!asks_first).then_some(true));
        assert_eq!(in_profile(&out).as_deref(), Some("p2"), "but it is known");
        assert_eq!((opens(&out), http_paths(&out)), (0, Vec::new()));

        let out = step(&mut core, AWAY + 2, vec![enter("p1")]);
        let id = effect_id(&out, "/v1/profiles/p1/enter");
        let out = step(&mut core, AWAY + 3, vec![entered(&id, "p1")]);
        assert_eq!(picker(&out), Some(false));
        assert_eq!(meant(&out, "/v1/screens/home"), [Some("p1")]);
    }
}

#[test]
fn the_picker_a_viewer_opened_stays_when_the_profile_changes_elsewhere() {
    let (mut core, asked) = asked_in_p1();
    let to_picker = ev(json!({"type": "address", "address": "/profiles"}));
    let out = step(&mut core, 8, vec![to_picker]);
    assert_eq!(opens(&out), 1);
    let out = step(&mut core, 9, vec![list_in(&asked, Some("p2"))]);
    assert_eq!((opens(&out), http_paths(&out)), (0, Vec::new()));

    // Nobody has come in here yet, so there is nobody to follow.
    let (mut core, _) = member(3_600);
    let out = step(&mut core, 4, vec![enter("p2")]);
    let id = effect_id(&out, ENTER_P2);
    let out = step(&mut core, 5, vec![http_done(&id, 503, None)]);
    let asked = effect_id(&out, PROFILES);
    let out = step(&mut core, 6, vec![list_in(&asked, Some("p2"))]);
    assert_eq!((in_profile(&out), opens(&out)), (None, 0), "{:?}", out.view);
}

#[test]
fn after_a_renewal_the_question_goes_before_a_batch_that_waited_longer() {
    // A page is on its way when a renewal starts, so its conflict comes while a batch waits.
    let begun = || {
        let mut core = inside_p1();
        let page = ev(json!({"type": "address", "address": "/browse"}));
        let out = step(&mut core, 6, vec![page]);
        let page = effect_id(&out, "/v1/screens/home");
        let read = ev(json!({"id": "r1", "type": "action",
            "action": {"action": "request", "method": "GET", "path": "/v1/changes"}}));
        step(&mut core, 7, vec![read]);
        let out = step(&mut core, 8, vec![http_done("r1", 401, None)]);
        let refresh = effect_id(&out, "/v1/auth/refresh");
        let out = step(&mut core, 9, vec![batch("b1"), another_profile(&page)]);
        assert_eq!(http_paths(&out), [""; 0], "all of it waits for the token");
        (core, refresh)
    };
    // With a new token, and with none, when they go on the token in hand.
    for (status, body) in [(200, Some(tokens(3_600))), (503, None)] {
        let (mut core, refresh) = begun();
        let out = step(&mut core, 10, vec![http_done(&refresh, status, body)]);
        assert_eq!(
            (sent(&out, PROFILES), sent(&out, COMMANDS)),
            (1, 0),
            "{status}"
        );
        let asked = effect_id(&out, PROFILES);
        let out = step(&mut core, 11, vec![list_in(&asked, Some("p1"))]);
        assert_eq!(effect_id(&out, COMMANDS), "b1");
    }
}

/// The session as the host kept it last.
fn kept_session(out: &CoreOut) -> Option<Body> {
    let of = |effect: &contract::core_msg::Effect| match &effect.body {
        EffectBody::Secret { name, value, .. } if name == "session.pb" => value.clone(),
        _ => None,
    };
    out.effects.iter().rev().find_map(of)
}

#[test]
fn a_picker_that_waits_is_still_there_after_a_restart() {
    let hide = json!({"type": "visibility", "visible": false});
    for before_the_end in [vec![], vec![json!({"type": "activity"}), hide]] {
        let (mut core, out) = member(3_600);
        let list = effect_id(&out, PROFILES);
        let out = step(&mut core, 4, vec![list_in(&list, None), enter("p1")]);
        let id = effect_id(&out, "/v1/profiles/p1/enter");
        let mut kept = kept_session(&step(&mut core, 5, vec![entered(&id, "p1")]));
        let out = step(&mut core, AWAY, vec![ev(json!({"type": "activity"}))]);
        assert_eq!(picker(&out), Some(true));
        kept = kept_session(&out).or(kept);
        for (later, event) in (1..).zip(before_the_end) {
            let out = step(&mut core, AWAY + later * 60_000, vec![ev(event)]);
            kept = kept_session(&out).or(kept);
        }

        // The app is closed and opened again at once.
        let mut core = self::core();
        let now = AWAY + 200_000;
        let first = step(&mut core, now, Vec::new());
        let session = first.effects[1].id.clone();
        let out = step(&mut core, now + 1, vec![secret_done(&session, kept)]);
        let refresh = effect_id(&out, "/v1/auth/refresh");
        let out = step(
            &mut core,
            now + 2,
            vec![http_done(&refresh, 200, Some(tokens(3_600)))],
        );
        let list = effect_id(&out, PROFILES);
        let out = step(&mut core, now + 3, vec![list_in(&list, None)]);
        assert_eq!(picker(&out), Some(true), "opened with nobody picked");
    }
}

/// A host that kept a session in `p1`, last used long ago, and starts again. Gives the id of the
/// first list of profiles.
fn back_after_a_long_time() -> (Core, String) {
    let (mut core, out) = member(3_600);
    let list = effect_id(&out, PROFILES);
    let out = step(&mut core, 4, vec![list_in(&list, None), enter("p1")]);
    let id = effect_id(&out, "/v1/profiles/p1/enter");
    let kept = kept_session(&step(&mut core, 5, vec![entered(&id, "p1")]));
    let mut core = self::core();
    let first = step(&mut core, AWAY, Vec::new());
    let session = first.effects[1].id.clone();
    let out = step(&mut core, AWAY + 1, vec![secret_done(&session, kept)]);
    let refresh = effect_id(&out, "/v1/auth/refresh");
    let renewed = http_done(&refresh, 200, Some(tokens(3_600)));
    let out = step(&mut core, AWAY + 2, vec![renewed]);
    (core, effect_id(&out, PROFILES))
}

/// A key, and then the page put away and back: all of it is use, and none of it is a PIN.
fn used_before_the_list_came(core: &mut Core) {
    for (later, event) in [
        json!({"type": "activity"}),
        json!({"type": "visibility", "visible": false}),
        json!({"type": "visibility", "visible": true}),
    ]
    .into_iter()
    .enumerate()
    {
        let out = step(core, AWAY + 1_000 + later as u64, vec![ev(event)]);
        assert_eq!(
            picker(&out),
            None,
            "nobody knows yet that there is a choice"
        );
    }
}

#[test]
fn a_key_pressed_before_the_profiles_are_known_does_not_pay_for_the_time_away() {
    let (mut core, list) = back_after_a_long_time();
    used_before_the_list_came(&mut core);
    let out = step(&mut core, AWAY + 1_500, vec![list_in(&list, Some("p1"))]);
    assert_eq!(picker(&out), Some(true), "opened with nobody picked");
}

#[test]
fn the_picker_stays_owed_while_the_server_is_out_of_reach_and_holds_nobody() {
    let (mut core, list) = back_after_a_long_time();
    used_before_the_list_came(&mut core);
    let gone = EventBody::HttpFailed {
        reason: contract::core_msg::NoAnswerReason::Offline,
    };
    let id = Some(list);
    let out = step(&mut core, AWAY + 1_500, vec![Event { id, body: gone }]);
    assert_eq!(picker(&out), None);
    // The viewer goes where they like meanwhile.
    let films = ev(json!({"type": "address", "address": contract::address::FILMS}));
    let out = step(&mut core, AWAY + 1_600, vec![films]);
    assert_eq!(sent(&out, "/v1/screens/films"), 1);
    // The list is asked for again by itself, and then the picker comes.
    let out = step(&mut core, AWAY + 3_500, Vec::new());
    let list = effect_id(&out, PROFILES);
    let out = step(&mut core, AWAY + 3_600, vec![list_in(&list, Some("p1"))]);
    assert_eq!(picker(&out), Some(true));
}

#[test]
fn one_profile_or_nobody_signed_in_is_never_held_by_an_owed_picker() {
    let (mut core, list) = back_after_a_long_time();
    used_before_the_list_came(&mut core);
    let alone = pb::<ProfileList>(json!({"profiles": [profile("p1")], "active": "p1"}));
    let out = step(
        &mut core,
        AWAY + 1_500,
        vec![http_done(&list, 200, Some(alone))],
    );
    assert_eq!(picker(&out), None);
    // The time away is over for them, and is kept so.
    let out = step(
        &mut core,
        AWAY + 40_000,
        vec![ev(json!({"type": "activity"}))],
    );
    assert!(kept_session(&out).is_some());

    let (mut core, list) = back_after_a_long_time();
    let leave = json!({"type": "action", "action": {"action": "sign_out", "everywhere": false}});
    let out = step(&mut core, AWAY + 1_000, vec![ev(leave)]);
    assert_eq!(picker(&out), Some(false));
    let late = vec![list_in(&list, Some("p1")), ev(json!({"type": "activity"}))];
    let out = step(&mut core, AWAY + 1_500, late);
    assert_eq!(picker(&out), None);
}

#[test]
fn a_list_asked_for_only_for_the_picker_holds_no_batch() {
    let (mut core, list) = back_after_a_long_time();
    // While the list is on its way, and while it waits to be asked for again.
    let out = step(&mut core, AWAY + 1_000, vec![batch("b1")]);
    assert_eq!(meant(&out, COMMANDS), [Some("p1")], "held for the picker");
    let late = EventBody::HttpFailed {
        reason: contract::core_msg::NoAnswerReason::Timeout,
    };
    let id = Some(list);
    step(&mut core, AWAY + 1_100, vec![Event { id, body: late }]);
    let home = ev(json!({"type": "address", "address": "/browse"}));
    let out = step(&mut core, AWAY + 1_200, vec![home]);
    let page = effect_id(&out, "/v1/screens/home");
    step(&mut core, AWAY + 1_300, vec![http_done(&page, 200, None)]);
    let out = step(
        &mut core,
        AWAY + 1_400,
        vec![http_done("b1", 200, None), batch("b2")],
    );
    assert_eq!(meant(&out, COMMANDS), [Some("p1")], "held for the picker");
    step(&mut core, AWAY + 1_500, vec![http_done("b2", 200, None)]);

    // The same list asked for again, and now a conflict: that one is a question of its own, and
    // what was asked before it does not answer it.
    let out = step(&mut core, AWAY + 3_100, vec![batch("b3")]);
    assert_eq!((sent(&out, PROFILES), sent(&out, COMMANDS)), (1, 1));
    let before = effect_id(&out, PROFILES);
    let out = step(
        &mut core,
        AWAY + 3_200,
        vec![another_profile("b3"), batch("b4")],
    );
    assert_eq!((sent(&out, PROFILES), sent(&out, COMMANDS)), (1, 0));
    let asked = effect_id(&out, PROFILES);
    let out = step(&mut core, AWAY + 3_300, vec![list_in(&before, Some("p1"))]);
    assert_eq!(sent(&out, COMMANDS), 0, "too old to say");
    let out = step(&mut core, AWAY + 3_400, vec![list_in(&asked, Some("p1"))]);
    assert_eq!(effect_id(&out, COMMANDS), "b4");
    assert_eq!(picker(&out), Some(true), "and the picker is still owed");
}
