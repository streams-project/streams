//! The account actions: what each sends, what a screen is told, and what a refusal says.

use contract::Body;
use contract::account::{
    CodeSent, CodeSignIn, Confirm, Confirmed, DeviceDecision, Done, PasswordSignIn, RecoveryFinish,
    SignUp, SignedIn,
};
use contract::core_msg::{
    AccountStep, AccountStepState, AccountStepView, CoreConfig, CoreIn, CoreInTag, CoreOut,
    EffectBody, Event, EventBody, NoAnswerReason, SessionState,
};
use contract::error::ErrorBody;
use contract::version::WireDate;
use contract_proto::convert::ProtoWire as _;
use platform_core::proto::step_proto;
use platform_core::{Core, Wire};
use serde_json::{Value, json};

const CONFIG: &str = r#"{"app":"a","class":"desktop","contract":"2026-11-05","form":"desktop",
  "mode":"local","os":"o","seed":"00112233445566778899aabbccddeeff","type":"core_config",
  "version":"1.0.0"}"#;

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

fn answer(core: &mut Core, mono_ms: u64, id: &str, status: u32, body: Body) -> CoreOut {
    step(
        core,
        mono_ms,
        vec![Event {
            id: Some(id.to_owned()),
            body: EventBody::HttpDone {
                status,
                headers: Default::default(),
                body: Some(body),
            },
        }],
    )
}

fn refusal(code: &str, label: &str) -> Body {
    pb::<ErrorBody>(json!({"code": code, "label": label, "build": "b"}))
}

fn tokens() -> Body {
    pb::<SignedIn>(json!({
        "user_id": "u1",
        "email": "ada@example.test",
        "access_token": "at",
        "refresh_token": "rt",
        "expires_in": 900,
    }))
}

/// What the screen was told of the account action, when it was told anything.
fn told(out: &CoreOut) -> Option<AccountStepView> {
    out.view.as_ref().and_then(|view| view.account.clone())
}

fn stands(out: &CoreOut) -> (AccountStep, AccountStepState) {
    let view = told(out).unwrap_or_else(|| panic!("nothing was told in {out:?}"));
    (view.step, view.state)
}

/// The labels of every notice in this step.
fn notices(out: &CoreOut) -> Vec<String> {
    out.effects
        .iter()
        .filter_map(|effect| match &effect.body {
            EffectBody::View {
                notice: Some(notice),
                ..
            } => Some(notice.label.clone()),
            _ => None,
        })
        .collect()
}

fn join(name: &str) -> Value {
    json!({
        "action": "sign_up",
        "email": " ada@example.test ",
        "password": "long-enough",
        "name": name,
    })
}

const SIGN_UP: &str = "/v1/auth/signup";
const PASSWORD: &str = "/v1/auth/password";

#[test]
fn a_new_account_is_made_and_signed_in_to_with_no_second_press() {
    let mut core = visitor();
    let out = action(&mut core, 10, &join("  Ada  King Lovelace "));
    assert_eq!(
        stands(&out),
        (AccountStep::SignUp, AccountStepState::Sending)
    );
    let sent: SignUp = sent_body(&out, SIGN_UP);
    assert_eq!(sent.email, "ada@example.test");
    assert_eq!(
        (sent.first_name.as_str(), sent.last_name.as_str()),
        ("Ada King", "Lovelace")
    );

    let made = answer(
        &mut core,
        20,
        &id_of(&out, SIGN_UP),
        200,
        pb::<Done>(json!({"done": true})),
    );
    let next: PasswordSignIn = sent_body(&made, PASSWORD);
    assert_eq!(
        (next.email.as_str(), next.password.as_str()),
        ("ada@example.test", "long-enough")
    );
    assert_eq!(told(&made), None, "still the one action, still sending");

    let inside = answer(&mut core, 30, &id_of(&made, PASSWORD), 200, tokens());
    let session = inside.view.as_ref().unwrap().session.as_ref().unwrap();
    assert_eq!(session.state, SessionState::SignedIn);
    assert_eq!(stands(&inside).1, AccountStepState::Idle);
}

#[test]
fn a_name_of_one_word_has_no_family_name() {
    let mut core = visitor();
    let sent: SignUp = sent_body(&action(&mut core, 10, &join("Ada")), SIGN_UP);
    assert_eq!(
        (sent.first_name.as_str(), sent.last_name.as_str()),
        ("Ada", "")
    );
}

/// The server says the same for a taken address and a free one, so the sign in that follows is
/// the first to fail, and "that email or password is not right" would be a strange thing to read
/// after choosing both.
#[test]
fn a_taken_address_reads_as_a_sign_up_that_did_not_work() {
    let mut core = visitor();
    let out = action(&mut core, 10, &join("Ada"));
    let made = answer(
        &mut core,
        20,
        &id_of(&out, SIGN_UP),
        200,
        pb::<Done>(json!({"done": true})),
    );
    let refused = answer(
        &mut core,
        30,
        &id_of(&made, PASSWORD),
        403,
        refusal("refused", "error.sign_in"),
    );
    assert_eq!(
        stands(&refused),
        (AccountStep::SignUp, AccountStepState::Failed)
    );
    assert_eq!(notices(&refused), ["error.sign_up"]);
}

/// A password is held only while its own request is on its way.
#[test]
fn a_held_password_is_gone_however_the_sign_up_ends() {
    let ends: [fn(&mut Core, &str) -> CoreOut; 4] = [
        |core, id| answer(core, 20, id, 400, refusal("bad_request", "error.password")),
        |core, id| {
            step(
                core,
                20,
                vec![Event {
                    id: Some(id.to_owned()),
                    body: EventBody::HttpFailed {
                        reason: NoAnswerReason::Offline,
                    },
                }],
            )
        },
        |core, id| {
            step(
                core,
                20,
                vec![Event {
                    id: Some(id.to_owned()),
                    body: EventBody::Cancelled,
                }],
            )
        },
        // The viewer goes to another page before the answer.
        |core, id| {
            step(
                core,
                15,
                vec![ev(json!({"type": "address", "address": "/help"}))],
            );
            answer(core, 20, id, 200, pb::<Done>(json!({"done": true})))
        },
    ];
    for (nth, end) in ends.into_iter().enumerate() {
        let mut core = visitor();
        let out = action(&mut core, 10, &join("Ada"));
        let ended = end(&mut core, &id_of(&out, SIGN_UP));
        assert!(!paths(&ended).contains(&PASSWORD.to_owned()), "way {nth}");
        // A later action that ends well must not find the old password waiting.
        let next = action(
            &mut core,
            40,
            &json!({"action": "send_code", "email": "ada@example.test"}),
        );
        let sent = answer(
            &mut core,
            50,
            &id_of(&next, "/v1/auth/code"),
            200,
            pb::<CodeSent>(json!({"expires_in": 900})),
        );
        assert!(!paths(&sent).contains(&PASSWORD.to_owned()), "way {nth}");
    }
}

#[test]
fn a_sent_code_says_when_it_ends_and_when_another_may_be_asked_for() {
    let mut core = visitor();
    let out = action(
        &mut core,
        10,
        &json!({"action": "send_code", "email": "ada@example.test"}),
    );
    assert_eq!(
        stands(&out),
        (AccountStep::SendCode, AccountStepState::Sending)
    );
    let sent = answer(
        &mut core,
        20,
        &id_of(&out, "/v1/auth/code"),
        200,
        pb::<CodeSent>(json!({"expires_in": 900})),
    );
    let view = told(&sent).unwrap();
    assert_eq!(view.state, AccountStepState::Done);
    assert_eq!(view.expires_in, Some(900));
    assert_eq!(view.resend_in, Some(30));
}

#[test]
fn a_code_is_sent_as_the_server_keeps_it_and_a_wrong_one_is_named_as_a_code() {
    let mut core = visitor();
    let out = action(
        &mut core,
        10,
        &json!({"action": "sign_in_code", "email": "ada@example.test", "code": " 12-3 4"}),
    );
    let path = "/v1/auth/code/verify";
    assert_eq!(sent_body::<CodeSignIn>(&out, path).code, "1234");
    for typed in [
        "\u{0661}\u{0662}\u{0663}\u{0664}",
        "\u{06F1}\u{06F2} \u{06F3}\u{06F4}",
    ] {
        let out = action(
            &mut core,
            15,
            &json!({"action": "sign_in_code", "email": "ada@example.test", "code": typed}),
        );
        assert_eq!(sent_body::<CodeSignIn>(&out, path).code, "1234", "{typed}");
    }
    let out = action(
        &mut core,
        16,
        &json!({"action": "sign_in_code", "email": "ada@example.test", "code": "1234"}),
    );
    let refused = answer(
        &mut core,
        20,
        &id_of(&out, path),
        403,
        refusal("refused", "error.sign_in"),
    );
    assert_eq!(notices(&refused), ["error.code"]);
    assert_eq!(
        stands(&refused),
        (AccountStep::SignInCode, AccountStepState::Failed)
    );

    // A wrong password keeps its own words.
    let out = action(
        &mut core,
        30,
        &json!({"action": "sign_in", "email": "ada@example.test", "password": "wrong"}),
    );
    let refused = answer(
        &mut core,
        40,
        &id_of(&out, PASSWORD),
        403,
        refusal("refused", "error.sign_in"),
    );
    assert_eq!(notices(&refused), ["error.sign_in"]);
}

#[test]
fn a_new_password_is_set_and_signed_in_with() {
    let mut core = visitor();
    let start = action(
        &mut core,
        10,
        &json!({"action": "start_recovery", "email": "ada@example.test"}),
    );
    let sent = answer(
        &mut core,
        20,
        &id_of(&start, "/v1/auth/recovery/start"),
        200,
        pb::<Done>(json!({"done": true})),
    );
    assert_eq!(
        stands(&sent),
        (AccountStep::StartRecovery, AccountStepState::Done)
    );
    assert_eq!(told(&sent).unwrap().resend_in, Some(30));

    let finish = action(
        &mut core,
        30,
        &json!({
            "action": "finish_recovery",
            "email": "ada@example.test",
            "code": "12 34",
            "new_password": "a-new-password",
        }),
    );
    let path = "/v1/auth/recovery/finish";
    assert_eq!(sent_body::<RecoveryFinish>(&finish, path).code, "1234");
    let set = answer(
        &mut core,
        40,
        &id_of(&finish, path),
        200,
        pb::<Done>(json!({"done": true})),
    );
    assert_eq!(
        sent_body::<PasswordSignIn>(&set, PASSWORD).password,
        "a-new-password"
    );
}

#[test]
fn an_address_that_cannot_be_one_is_refused_with_no_request() {
    for (nth, ask) in [
        json!({"action": "send_code", "email": "  "}),
        json!({"action": "start_recovery", "email": "ada"}),
        json!({"action": "sign_in", "email": "@example.test", "password": "p"}),
        json!({"action": "sign_up", "email": "a da@example.test", "password": "p", "name": "A"}),
    ]
    .iter()
    .enumerate()
    {
        let mut core = visitor();
        let out = action(&mut core, 10, ask);
        assert_eq!(paths(&out), Vec::<String>::new(), "ask {nth}");
        assert_eq!(notices(&out), ["error.email"], "ask {nth}");
        assert_eq!(stands(&out).1, AccountStepState::Failed, "ask {nth}");
    }
}

/// The viewer pressed something else, so the old answer has nobody to speak to.
#[test]
fn a_refusal_the_viewer_moved_on_from_says_nothing() {
    let mut core = visitor();
    let old = action(
        &mut core,
        10,
        &json!({"action": "sign_in", "email": "ada@example.test", "password": "wrong"}),
    );
    action(
        &mut core,
        20,
        &json!({"action": "send_code", "email": "ada@example.test"}),
    );
    let late = answer(
        &mut core,
        30,
        &id_of(&old, PASSWORD),
        403,
        refusal("refused", "error.sign_in"),
    );
    assert_eq!(notices(&late), Vec::<String>::new());
    assert_eq!(told(&late), None);
}

fn member() -> Core {
    let mut core = visitor();
    let out = action(
        &mut core,
        10,
        &json!({"action": "sign_in", "email": "ada@example.test", "password": "long-enough"}),
    );
    answer(&mut core, 20, &id_of(&out, PASSWORD), 200, tokens());
    core
}

#[test]
fn a_member_answers_a_device_and_a_code_nobody_shows_reads_as_a_wrong_code() {
    for (word, path, step_word) in [
        (
            "approve_device",
            "/v1/auth/device/approve",
            AccountStep::ApproveDevice,
        ),
        (
            "deny_device",
            "/v1/auth/device/deny",
            AccountStep::DenyDevice,
        ),
    ] {
        let mut core = member();
        let ask = json!({"action": word, "user_code": "bcdf-ghjk"});
        let out = action(&mut core, 30, &ask);
        assert_eq!(
            sent_body::<DeviceDecision>(&out, path).user_code,
            "BCDFGHJK"
        );
        let done = answer(
            &mut core,
            40,
            &id_of(&out, path),
            200,
            pb::<Done>(json!({"done": true})),
        );
        assert_eq!(stands(&done), (step_word, AccountStepState::Done));

        let out = action(&mut core, 50, &ask);
        let gone = answer(
            &mut core,
            60,
            &id_of(&out, path),
            404,
            refusal("not_found", "not_found"),
        );
        assert_eq!(notices(&gone), ["error.code"]);

        // Somebody already answered it, which is not the same as a wrong code.
        let out = action(&mut core, 70, &ask);
        let decided = answer(
            &mut core,
            80,
            &id_of(&out, path),
            403,
            refusal("refused", "error.device_decided"),
        );
        assert_eq!(notices(&decided), ["error.device_decided"]);

        let blank = action(&mut core, 90, &json!({"action": word, "user_code": " - "}));
        assert_eq!(paths(&blank), Vec::<String>::new());
        assert_eq!(notices(&blank), ["error.code"]);
    }
}

#[test]
fn a_proof_says_how_long_it_holds_and_a_wrong_code_is_named_as_one() {
    let mut core = member();
    let path = "/v1/auth/confirm";
    let out = action(
        &mut core,
        30,
        &json!({"action": "confirm", "code": "12 34"}),
    );
    assert_eq!(
        sent_body::<Confirm>(&out, path),
        Confirm {
            password: None,
            code: Some("1234".to_owned()),
        }
    );
    let refused = answer(
        &mut core,
        40,
        &id_of(&out, path),
        403,
        refusal("refused", "error.sign_in"),
    );
    assert_eq!(notices(&refused), ["error.code"]);

    let out = action(
        &mut core,
        50,
        &json!({"action": "confirm", "password": "long-enough"}),
    );
    let held = answer(
        &mut core,
        60,
        &id_of(&out, path),
        200,
        pb::<Confirmed>(json!({"valid_s": 300})),
    );
    assert_eq!(told(&held).unwrap().expires_in, Some(300));
}
