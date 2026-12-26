//! Device sign in: the core asks for a code, polls and hands the tokens to the normal sign in.
//! The host only draws `view.device_sign_in`. Time is scripted, so every wait is read exactly.

use std::collections::BTreeMap;

use contract::Body;
use contract::account::{
    DeviceCode, DeviceCodeRequest, DeviceTokenAnswer, DeviceTokenRequest, SignedIn,
};
use contract::core_msg::{
    CoreConfig, CoreIn, CoreInTag, CoreOut, DeviceSignInState, EffectBody, Event, EventBody,
    HttpClass, SessionState, Target,
};
use contract::error::ErrorBody;
use contract::kept::KeptSession;
use contract::version::WireDate;
use contract_proto::convert::ProtoWire as _;
use platform_core::proto::step_proto;
use platform_core::{Core, Wire};
use serde_json::{Value, json};

const CONFIG: &str = r#"{"app":"a","class":"tv","contract":"2026-11-05","form":"tv",
  "mode":"local","os":"o","seed":"00112233445566778899aabbccddeeff","type":"core_config",
  "version":"1.0.0"}"#;

const CODE: &str = "/v1/auth/device/code";
const TOKEN: &str = "/v1/auth/device/token";
const SECRET_CODE: &str = "device-code-that-stays-inside";

fn open_core() -> Core {
    let config: CoreConfig = serde_json::from_str(CONFIG).unwrap();
    Core::open_proto(&config.encode_proto().unwrap()).unwrap()
}

fn pb<T: platform_core::wire::Wired + serde::de::DeserializeOwned>(value: Value) -> Body {
    let typed: T = serde_json::from_value(value).unwrap();
    Wire::Proto.write(&typed).unwrap()
}

fn step(core: &mut Core, mono_ms: u64, events: Vec<Event>) -> CoreOut {
    let input = CoreIn {
        contract: WireDate::current(),
        tag: CoreInTag::default(),
        now_ms: 1_793_836_800_000_u64 + mono_ms,
        mono_ms,
        events,
    };
    let out = step_proto(core, &input.encode_proto().unwrap()).unwrap();
    CoreOut::decode_proto(&out).unwrap()
}

fn ev(value: Value) -> Event {
    serde_json::from_value(value).unwrap()
}

fn paths(out: &CoreOut) -> Vec<String> {
    out.effects
        .iter()
        .filter_map(|effect| match &effect.body {
            EffectBody::Http { path, .. } => Some(path.clone()),
            _ => None,
        })
        .collect()
}

fn id_of(out: &CoreOut, path: &str) -> String {
    out.effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Http { path: p, .. } if p == path => Some(effect.id.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no request for {path} in {out:?}"))
}

fn sent_body<T: platform_core::wire::Wired>(out: &CoreOut, path: &str) -> T {
    let body = out
        .effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Http {
                path: p,
                body: Some(body),
                ..
            } if p == path => Some(body),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no request with body for {path} in {out:?}"));
    Wire::Proto.read(body.as_bytes()).expect("protobuf body")
}

/// A core that knows no session was kept. Hello stays unanswered, so no wake here comes from it.
fn visitor() -> Core {
    let mut core = open_core();
    let first = step(&mut core, 0, Vec::new());
    let kept = first.effects[1].id.clone();
    step(
        &mut core,
        1,
        vec![Event {
            id: Some(kept),
            body: EventBody::SecretDone { value: None },
        }],
    );
    core
}

fn action(core: &mut Core, mono_ms: u64, action: &Value) -> CoreOut {
    step(
        core,
        mono_ms,
        vec![ev(json!({"id": "a1", "type": "action", "action": action}))],
    )
}

fn press(core: &mut Core, mono_ms: u64) -> CoreOut {
    action(
        core,
        mono_ms,
        &json!({"action": "device_sign_in", "device_name": "Living room TV"}),
    )
}

fn stop(core: &mut Core, mono_ms: u64) -> CoreOut {
    action(core, mono_ms, &json!({"action": "device_sign_in_stop"}))
}

fn code_answer(device_code: &str, user_code: &str, expires_in: u32, interval: u32) -> Body {
    pb::<DeviceCode>(json!({
        "device_code": device_code,
        "user_code": user_code,
        "verification_uri": "https://sign.example/tv",
        "verification_uri_complete": format!("https://sign.example/tv?code={user_code}"),
        "expires_in": expires_in,
        "interval": interval,
    }))
}

fn done(core: &mut Core, mono_ms: u64, id: &str, status: u32, body: Body) -> CoreOut {
    step(
        core,
        mono_ms,
        vec![Event {
            id: Some(id.to_string()),
            body: EventBody::HttpDone {
                status,
                headers: BTreeMap::new(),
                body: Some(body),
            },
        }],
    )
}

fn failed(core: &mut Core, mono_ms: u64, id: &str, reason: &str) -> CoreOut {
    step(
        core,
        mono_ms,
        vec![ev(
            json!({"id": id, "type": "http_failed", "reason": reason}),
        )],
    )
}

fn word(core: &mut Core, mono_ms: u64, id: &str, word: &str) -> CoreOut {
    done(
        core,
        mono_ms,
        id,
        200,
        pb::<DeviceTokenAnswer>(json!({"poll": word})),
    )
}

/// A visitor who pressed at 10 and read a code at 20, so the first poll is due at 5020.
fn showing() -> Core {
    let mut core = visitor();
    let out = press(&mut core, 10);
    let id = id_of(&out, CODE);
    let body = code_answer(SECRET_CODE, "BCDFGHJK", 900, 5);
    done(&mut core, 20, &id, 200, body);
    core
}

/// The poll that goes out at this moment.
fn poll(core: &mut Core, mono_ms: u64) -> String {
    let out = step(core, mono_ms, Vec::new());
    id_of(&out, TOKEN)
}

fn signed_in_json() -> Value {
    json!({
        "user_id": "u1",
        "email": "a@b.example",
        "access_token": "access-1",
        "refresh_token": "refresh-1",
        "expires_in": 900,
    })
}

fn tokens() -> Body {
    pb::<DeviceTokenAnswer>(json!({"signed_in": signed_in_json()}))
}

fn error(code: &str, retry_after_s: Option<u32>) -> Body {
    let mut body = json!({"code": code, "label": "a-label", "build": "b"});
    if let Some(seconds) = retry_after_s {
        body["retry_after_s"] = json!(seconds);
    }
    pb::<ErrorBody>(body)
}

fn dsi(out: &CoreOut) -> &contract::core_msg::DeviceSignInView {
    out.view
        .as_ref()
        .and_then(|v| v.device_sign_in.as_ref())
        .expect("device_sign_in view")
}

#[test]
fn n9_the_core_asks_for_a_code_and_the_view_shows_what_a_viewer_reads() {
    let mut core = visitor();
    let out = press(&mut core, 10);
    assert_eq!(paths(&out), [CODE]);
    assert_eq!(
        sent_body::<DeviceCodeRequest>(&out, CODE).device_name,
        "Living room TV"
    );
    assert!(matches!(
        &out.effects[0].body,
        EffectBody::Http { class: HttpClass::Plain, headers, .. } if !headers.contains_key("Authorization")
    ));
    assert_eq!(dsi(&out).state, DeviceSignInState::Waiting);
    assert_eq!(out.next_wake_ms, None);

    let id = id_of(&out, CODE);
    let body = code_answer(SECRET_CODE, "BCDFGHJK", 900, 5);
    let out = done(&mut core, 20, &id, 200, body);
    let view = dsi(&out);
    assert_eq!(view.state, DeviceSignInState::Waiting);
    assert_eq!(view.user_code.as_deref(), Some("BCDFGHJK"));
    assert_eq!(
        view.verification_uri.as_deref(),
        Some("https://sign.example/tv")
    );
    assert_eq!(
        view.verification_uri_complete.as_deref(),
        Some("https://sign.example/tv?code=BCDFGHJK")
    );
    assert_eq!(view.expires_in, Some(900));
    assert_eq!(out.next_wake_ms, Some(5_020));
    assert!(out.effects.is_empty());
}

#[test]
fn n9_authorization_pending_polls_again_one_interval_after_the_answer_arrived() {
    let mut core = showing();
    assert!(step(&mut core, 5_019, Vec::new()).effects.is_empty());
    let out = step(&mut core, 5_020, Vec::new());
    assert_eq!(paths(&out), [TOKEN]);
    assert_eq!(
        sent_body::<DeviceTokenRequest>(&out, TOKEN).device_code,
        SECRET_CODE
    );
    assert!(matches!(
        &out.effects[0].body,
        EffectBody::Http { headers, .. } if !headers.contains_key("Authorization")
    ));
    assert_eq!(out.next_wake_ms, None, "one poll at a time");

    // a slow answer moves the next poll, so it is never inside the interval
    let id = id_of(&out, TOKEN);
    let out = word(&mut core, 5_700, &id, "authorization_pending");
    assert_eq!(out.next_wake_ms, Some(10_700));
    assert!(out.view.is_none(), "nothing changed for the screen");
    assert!(out.effects.is_empty());
    assert!(paths(&step(&mut core, 10_699, Vec::new())).is_empty());
    assert_eq!(paths(&step(&mut core, 10_700, Vec::new())), [TOKEN]);
}

#[test]
fn n9_slow_down_adds_5_s_for_this_and_every_later_poll() {
    let mut core = showing();
    let id = poll(&mut core, 5_020);
    let out = word(&mut core, 5_030, &id, "slow_down");
    assert_eq!(out.next_wake_ms, Some(15_030));
    assert!(out.view.is_none());

    let id = poll(&mut core, 15_030);
    let out = word(&mut core, 15_040, &id, "authorization_pending");
    assert_eq!(out.next_wake_ms, Some(25_040), "the slower interval stays");

    let id = poll(&mut core, 25_040);
    let out = word(&mut core, 25_050, &id, "slow_down");
    assert_eq!(
        out.next_wake_ms,
        Some(40_050),
        "and each slow_down adds again"
    );
}

#[test]
fn n9_expired_token_fetches_a_new_code_with_no_press() {
    let mut core = showing();
    let id = poll(&mut core, 5_020);
    let out = word(&mut core, 5_030, &id, "slow_down");
    assert_eq!(out.next_wake_ms, Some(15_030));

    let id = poll(&mut core, 15_030);
    let out = word(&mut core, 15_040, &id, "expired_token");
    assert_eq!(dsi(&out).state, DeviceSignInState::Expired);
    assert_eq!(paths(&out), [CODE]);
    assert_eq!(
        sent_body::<DeviceCodeRequest>(&out, CODE).device_name,
        "Living room TV"
    );

    let id = id_of(&out, CODE);
    let body = code_answer("the-next-device-code", "LMNPQRST", 900, 5);
    let out = done(&mut core, 15_050, &id, 200, body);
    assert_eq!(dsi(&out).state, DeviceSignInState::Waiting);
    assert_eq!(dsi(&out).user_code.as_deref(), Some("LMNPQRST"));
    assert_eq!(
        out.next_wake_ms,
        Some(20_050),
        "a new code starts on the server's interval"
    );
    let out = step(&mut core, 20_050, Vec::new());
    assert_eq!(
        sent_body::<DeviceTokenRequest>(&out, TOKEN).device_code,
        "the-next-device-code"
    );
}

#[test]
fn n9_access_denied_shows_denied_and_a_press_asks_for_a_new_code() {
    let mut core = showing();
    let id = poll(&mut core, 5_020);
    let out = word(&mut core, 5_030, &id, "access_denied");
    assert_eq!(dsi(&out).state, DeviceSignInState::Denied);
    assert!(out.effects.is_empty());
    assert_eq!(out.next_wake_ms, None);
    assert!(step(&mut core, 60_000, Vec::new()).effects.is_empty());

    let out = press(&mut core, 70_000);
    assert_eq!(paths(&out), [CODE]);
    assert_eq!(dsi(&out).state, DeviceSignInState::Waiting);
}

#[test]
fn n9_tokens_feed_the_normal_sign_in_and_the_address_moves_to_the_picker() {
    let mut core = visitor();
    let out = step(
        &mut core,
        5,
        vec![ev(json!({"type": "address", "address": "/login"}))],
    );
    assert_eq!(
        out.view
            .as_ref()
            .and_then(|v| v.route.as_ref())
            .map(|r| r.target),
        Some(Target::SignIn)
    );
    let id = id_of(&press(&mut core, 10), CODE);
    let body = code_answer(SECRET_CODE, "BCDFGHJK", 900, 5);
    done(&mut core, 20, &id, 200, body);
    let id = poll(&mut core, 5_020);

    let out = done(&mut core, 5_030, &id, 200, tokens());
    let view = out.view.as_ref().expect("view");
    let session = view.session.as_ref().expect("session");
    assert_eq!(session.state, SessionState::SignedIn);
    assert_eq!(session.user_id.as_deref(), Some("u1"));
    assert_eq!(dsi(&out).state, DeviceSignInState::Idle);
    assert_eq!(
        view.route.as_ref().map(|r| r.target),
        Some(Target::Profiles)
    );
    assert_eq!(paths(&out), ["/v1/profiles"]);
    assert!(out.effects.iter().any(|e| matches!(
        &e.body,
        EffectBody::Secret { name, .. } if name == "session.pb"
    )));

    let text = serde_json::to_string(view).unwrap();
    assert!(!text.contains("access-1") && !text.contains("refresh-1"));

    // the code is spent, so nothing polls it again
    let later = step(&mut core, 30_000, Vec::new());
    assert!(later.effects.is_empty());
}

#[test]
fn n9_the_device_code_reaches_no_view_and_no_effect_but_its_poll() {
    let mut core = visitor();
    let mut outs = vec![press(&mut core, 10)];
    let id = id_of(&outs[0], CODE);
    let body = code_answer(SECRET_CODE, "BCDFGHJK", 900, 5);
    outs.push(done(&mut core, 20, &id, 200, body));
    let out = step(&mut core, 5_020, Vec::new());
    let id = id_of(&out, TOKEN);
    outs.push(word(&mut core, 5_030, &id, "authorization_pending"));
    outs.push(failed(&mut core, 5_040, "unknown-id", "offline"));
    outs.push(stop(&mut core, 5_050));
    let secret = SECRET_CODE.as_bytes();
    for out in &outs {
        let bytes = out.encode_proto().unwrap();
        assert!(!bytes.windows(secret.len()).any(|w| w == secret), "{out:?}");
    }
    let poll_bytes = out.encode_proto().unwrap();
    assert!(
        poll_bytes.windows(secret.len()).any(|w| w == secret),
        "the poll carries it"
    );
}

#[test]
fn n9_a_network_failure_keeps_polling_with_no_notice_and_backs_off() {
    let mut core = showing();
    let mut at = 5_020;
    // 2, 4, 8 and 16 s of back off, never under the 5 s interval
    for wait in [5_000, 5_000, 8_000, 16_000] {
        let id = poll(&mut core, at);
        let out = failed(&mut core, at + 10, &id, "offline");
        assert!(out.effects.is_empty(), "no notice");
        assert!(out.view.is_none(), "the code stays on the screen");
        at = at + 10 + wait;
        assert_eq!(out.next_wake_ms, Some(at));
    }
    let id = poll(&mut core, at);
    let out = failed(&mut core, at + 10, &id, "timeout");
    assert_eq!(out.next_wake_ms, Some(at + 10 + 32_000));
    at = at + 10 + 32_000;

    // one answer ends the back off
    let id = poll(&mut core, at);
    let out = word(&mut core, at + 10, &id, "authorization_pending");
    assert_eq!(out.next_wake_ms, Some(at + 10 + 5_000));
}

#[test]
fn n9_c5_a_network_return_cuts_a_retry_and_never_the_interval() {
    let mut core = showing();
    let online = || vec![ev(json!({"type": "network", "online": true}))];
    assert!(step(&mut core, 1_000, online()).effects.is_empty());

    let id = poll(&mut core, 5_020);
    failed(&mut core, 5_030, &id, "offline");
    let out = step(&mut core, 6_000, online());
    assert_eq!(paths(&out), [TOKEN]);
    let id = id_of(&out, TOKEN);
    word(&mut core, 6_010, &id, "authorization_pending");
    assert!(step(&mut core, 7_000, online()).effects.is_empty());
}

#[test]
fn n9_a_failed_code_request_keeps_asking_with_no_notice() {
    let mut core = visitor();
    let out = press(&mut core, 10);
    let id = id_of(&out, CODE);
    let out = failed(&mut core, 20, &id, "offline");
    assert_eq!(out.next_wake_ms, Some(2_020));
    assert!(out.effects.is_empty());
    assert!(out.view.is_none());
    let out = step(&mut core, 2_020, Vec::new());
    let id = id_of(&out, CODE);
    let out = failed(&mut core, 2_030, &id, "timeout");
    assert_eq!(out.next_wake_ms, Some(6_030));
    let out = step(&mut core, 6_030, Vec::new());
    let id = id_of(&out, CODE);
    let body = code_answer(SECRET_CODE, "BCDFGHJK", 900, 5);
    let out = done(&mut core, 6_040, &id, 200, body);
    assert_eq!(dsi(&out).user_code.as_deref(), Some("BCDFGHJK"));
    assert_eq!(out.next_wake_ms, Some(11_040));
}

#[test]
fn n9_a_503_unsupported_sets_off_and_a_press_asks_again() {
    let mut core = visitor();
    let id = id_of(&press(&mut core, 10), CODE);
    let out = done(&mut core, 20, &id, 503, error("unsupported", None));
    assert_eq!(dsi(&out).state, DeviceSignInState::Off);
    assert!(out.effects.is_empty());
    assert_eq!(out.next_wake_ms, None);
    assert!(step(&mut core, 60_000, Vec::new()).effects.is_empty());
    assert_eq!(paths(&press(&mut core, 70_000)), [CODE]);
}

#[test]
fn n9_a_503_from_an_outage_keeps_polling_and_keeps_the_code() {
    let mut core = showing();
    let id = poll(&mut core, 5_020);
    let out = done(&mut core, 5_030, &id, 503, error("overloaded", Some(10)));
    assert!(out.view.is_none());
    assert!(out.effects.is_empty());
    assert_eq!(out.next_wake_ms, Some(10_030));
    let id = poll(&mut core, 10_030);
    let out = done(&mut core, 10_040, &id, 500, Body::from("not protobuf"));
    assert_eq!(out.next_wake_ms, Some(15_040));
}

#[test]
fn n9_a_busy_answer_waits_as_long_as_the_server_says() {
    let mut core = showing();
    let id = poll(&mut core, 5_020);
    let out = done(&mut core, 5_030, &id, 429, error("rate_limited", Some(45)));
    assert_eq!(out.next_wake_ms, Some(50_030));
    assert!(out.effects.is_empty());
}

#[test]
fn n9_a_refusal_that_would_repeat_ends_it_with_the_servers_word() {
    let mut core = showing();
    let id = poll(&mut core, 5_020);
    let out = done(&mut core, 5_030, &id, 400, error("bad_request", None));
    assert_eq!(dsi(&out).state, DeviceSignInState::Off);
    assert!(out.effects.iter().any(|e| matches!(
        &e.body,
        EffectBody::View { notice: Some(n), .. } if n.label == "a-label"
    )));
    assert_eq!(out.next_wake_ms, None);

    let mut core = visitor();
    let id = id_of(&press(&mut core, 10), CODE);
    let out = done(&mut core, 20, &id, 404, Body::default());
    assert_eq!(dsi(&out).state, DeviceSignInState::Off);
    assert!(out.effects.iter().any(|e| matches!(
        &e.body,
        EffectBody::View { notice: Some(n), .. } if n.label == "problem-failed"
    )));
}

#[test]
fn n9_stop_ends_polling_and_clears_the_code_from_the_view() {
    let mut core = showing();
    let out = stop(&mut core, 1_000);
    assert_eq!(dsi(&out).state, DeviceSignInState::Idle);
    assert_eq!(out.next_wake_ms, None);
    assert!(step(&mut core, 5_020, Vec::new()).effects.is_empty());
}

#[test]
fn n9_an_answer_after_a_stop_is_dropped_tokens_and_all() {
    let mut core = showing();
    let id = poll(&mut core, 5_020);
    stop(&mut core, 5_021);
    let out = done(&mut core, 5_030, &id, 200, tokens());
    assert!(out.view.is_none());
    assert!(out.effects.is_empty());

    let mut core = showing();
    let id = poll(&mut core, 5_020);
    stop(&mut core, 5_021);
    assert_eq!(word(&mut core, 5_030, &id, "slow_down").next_wake_ms, None);

    // a code that lands after a stop shows nothing, and a new press is not confused by it
    let mut core = visitor();
    let old = id_of(&press(&mut core, 10), CODE);
    stop(&mut core, 11);
    let new = id_of(&press(&mut core, 12), CODE);
    let body = code_answer("an-old-device-code", "BCDFGHJK", 900, 5);
    let out = done(&mut core, 20, &old, 200, body);
    assert!(out.view.is_none());
    assert_eq!(out.next_wake_ms, None);
    let body = code_answer(SECRET_CODE, "LMNPQRST", 900, 5);
    let out = done(&mut core, 30, &new, 200, body);
    assert_eq!(dsi(&out).user_code.as_deref(), Some("LMNPQRST"));
}

#[test]
fn n9_a_second_press_on_a_live_code_changes_nothing() {
    let mut core = showing();
    let out = press(&mut core, 1_000);
    assert!(out.effects.is_empty());
    assert!(out.view.is_none());
    assert_eq!(out.next_wake_ms, Some(5_020));

    let mut core = visitor();
    assert_eq!(paths(&press(&mut core, 10)), [CODE]);
    assert!(paths(&press(&mut core, 11)).is_empty());
}

#[test]
fn n9_a_code_past_its_life_renews_itself_when_polls_cannot_reach_the_server() {
    let mut core = visitor();
    let id = id_of(&press(&mut core, 10), CODE);
    let body = code_answer(SECRET_CODE, "BCDFGHJK", 20, 5);
    done(&mut core, 20, &id, 200, body);

    // 5 s, 5 s, then a back off of 8 s that would run past the end of the code
    let id = poll(&mut core, 5_020);
    let out = failed(&mut core, 5_030, &id, "offline");
    assert_eq!(out.next_wake_ms, Some(10_030));
    let id = poll(&mut core, 10_030);
    let out = failed(&mut core, 10_040, &id, "offline");
    assert_eq!(out.next_wake_ms, Some(15_040));
    let id = poll(&mut core, 15_040);
    let out = failed(&mut core, 15_050, &id, "offline");
    assert_eq!(
        out.next_wake_ms,
        Some(20_020),
        "the wake comes at the end of the code"
    );

    // the dead code leaves the screen now, and the back off still decides when to ask
    let out = step(&mut core, 20_020, Vec::new());
    assert_eq!(dsi(&out).state, DeviceSignInState::Expired);
    assert!(out.effects.is_empty());
    assert_eq!(out.next_wake_ms, Some(23_050));
    assert_eq!(paths(&step(&mut core, 23_050, Vec::new())), [CODE]);
}

#[test]
fn n9_c5_a_code_that_runs_out_during_a_wait_the_server_asked_for_keeps_that_wait() {
    let mut core = visitor();
    let id = id_of(&press(&mut core, 10), CODE);
    let body = code_answer(SECRET_CODE, "BCDFGHJK", 20, 5);
    done(&mut core, 20, &id, 200, body);
    let id = poll(&mut core, 5_020);
    let out = done(&mut core, 5_030, &id, 429, error("rate_limited", Some(45)));
    assert_eq!(
        out.next_wake_ms,
        Some(20_020),
        "the end of the code comes first"
    );

    let out = step(&mut core, 20_020, Vec::new());
    assert_eq!(dsi(&out).state, DeviceSignInState::Expired);
    assert!(out.effects.is_empty());
    assert_eq!(out.next_wake_ms, Some(50_030));
    assert_eq!(paths(&step(&mut core, 50_030, Vec::new())), [CODE]);
}

#[test]
fn n9_a_poll_on_its_way_when_the_code_ends_still_counts() {
    let mut core = visitor();
    let id = id_of(&press(&mut core, 10), CODE);
    let body = code_answer(SECRET_CODE, "BCDFGHJK", 6, 5);
    done(&mut core, 20, &id, 200, body);
    let id = poll(&mut core, 5_020);
    let out = step(&mut core, 7_000, Vec::new());
    assert!(out.effects.is_empty(), "nothing replaces a poll on its way");
    let out = done(&mut core, 7_010, &id, 200, tokens());
    assert_eq!(
        out.view
            .as_ref()
            .and_then(|v| v.session.as_ref())
            .map(|s| s.state),
        Some(SessionState::SignedIn)
    );
}

#[test]
fn n9_a_cancelled_or_unsupported_request_counts_as_no_answer() {
    let mut core = showing();
    let id = poll(&mut core, 5_020);
    let out = step(
        &mut core,
        5_030,
        vec![ev(json!({"id": id, "type": "cancelled"}))],
    );
    assert_eq!(out.next_wake_ms, Some(10_030));
    let id = poll(&mut core, 10_030);
    let out = step(
        &mut core,
        10_040,
        vec![ev(json!({"id": id, "type": "unsupported"}))],
    );
    assert_eq!(out.next_wake_ms, Some(15_040));

    let mut core = visitor();
    let id = id_of(&press(&mut core, 10), CODE);
    let out = step(
        &mut core,
        20,
        vec![ev(json!({"id": id, "type": "cancelled"}))],
    );
    assert_eq!(out.next_wake_ms, Some(2_020));
}

#[test]
fn n9_an_unknown_word_or_a_body_that_does_not_read_keeps_polling() {
    let mut core = showing();
    let id = poll(&mut core, 5_020);
    // An unknown poll enum value (99) encoded as raw protobuf varint on field 2 (`poll`)
    let out = done(&mut core, 5_030, &id, 200, Body(vec![0x10, 99]));
    assert_eq!(out.next_wake_ms, Some(10_030));
    let id = poll(&mut core, 10_030);
    let out = done(&mut core, 10_040, &id, 200, Body::from("not protobuf"));
    assert_eq!(out.next_wake_ms, Some(15_040));
    let id = poll(&mut core, 15_040);
    let out = done(&mut core, 15_050, &id, 200, Body::default());
    assert_eq!(
        out.next_wake_ms,
        Some(20_050),
        "two misses stay under the interval"
    );

    let mut core = visitor();
    let id = id_of(&press(&mut core, 10), CODE);
    let out = done(&mut core, 20, &id, 200, Body::from("not protobuf"));
    assert_eq!(out.next_wake_ms, Some(2_020));
}

#[test]
fn n9_a_zero_interval_or_life_from_the_server_cannot_spin() {
    let mut core = visitor();
    let id = id_of(&press(&mut core, 10), CODE);
    let body = code_answer(SECRET_CODE, "BCDFGHJK", 0, 0);
    let out = done(&mut core, 20, &id, 200, body);
    assert_eq!(out.next_wake_ms, Some(5_020), "the default of RFC 8628 3.5");
    assert!(out.effects.is_empty());
    let out = step(&mut core, 5_020, Vec::new());
    assert_eq!(paths(&out), [CODE], "a new code, one interval later");
}

#[test]
fn n9_a_session_from_any_other_way_ends_a_running_sign_in() {
    let mut core = open_core();
    let first = step(&mut core, 0, Vec::new());
    let kept = first.effects[1].id.clone();
    let out = press(&mut core, 1);
    assert_eq!(paths(&out), [CODE], "the kept session is not known yet");
    let kept_session = pb::<KeptSession>(json!({
        "refresh_token": "r", "user_id": "u1", "email": "a@b.example"
    }));
    let out = step(
        &mut core,
        2,
        vec![Event {
            id: Some(kept),
            body: EventBody::SecretDone {
                value: Some(kept_session),
            },
        }],
    );
    assert_eq!(dsi(&out).state, DeviceSignInState::Idle);
    assert_eq!(
        out.view
            .as_ref()
            .and_then(|v| v.session.as_ref())
            .map(|s| s.state),
        Some(SessionState::SignedIn)
    );

    let mut core = showing();
    let out = action(
        &mut core,
        1_000,
        &json!({"action": "sign_in", "email": "a@b.example", "password": "x"}),
    );
    let id = id_of(&out, "/v1/auth/password");
    let body = pb::<SignedIn>(signed_in_json());
    let out = done(&mut core, 1_010, &id, 200, body);
    assert_eq!(dsi(&out).state, DeviceSignInState::Idle);
    assert!(!paths(&step(&mut core, 5_020, Vec::new())).contains(&TOKEN.to_string()));
}

#[test]
fn n9_a_member_press_does_nothing() {
    let mut core = showing();
    let id = poll(&mut core, 5_020);
    done(&mut core, 5_030, &id, 200, tokens());
    let out = press(&mut core, 5_040);
    assert!(!paths(&out).contains(&CODE.to_string()));
    assert!(out.view.is_none());
}

#[test]
fn n9_an_upgrade_answer_stops_polling() {
    let mut core = showing();
    let id = poll(&mut core, 5_020);
    let out = done(&mut core, 5_030, &id, 426, error("upgrade_required", None));
    assert_eq!(
        out.view
            .as_ref()
            .and_then(|v| v.route.as_ref())
            .map(|r| r.target),
        Some(Target::Upgrade)
    );
    assert_eq!(dsi(&out).state, DeviceSignInState::Idle);
    assert_eq!(out.next_wake_ms, None);
    assert!(press(&mut core, 6_000).effects.is_empty());
}
