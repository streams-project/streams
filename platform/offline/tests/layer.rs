//! The layer around a core that only records what it is handed and answers what the test says.
//! Whole sessions run in kit/core; these rules are the layer's own, so each one is held here.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use contract::Body;
use contract::command::{Changes, CommandBatch, CommandOp};
use contract::core_msg::{
    Action, BodyTarget, CoreIn, CoreInTag, CoreOut, CoreOutTag, Effect, EffectBody, Event,
    EventBody, HttpClass, HttpMethod, SessionState, SessionView, StoreOp, View,
};
use contract::kept::KeptCommand;
use contract::version::WireDate;
use core_rules::{Step, Wire};
use offline::queue::SESSION_MAX;
use offline::{Config, Layer};
use serde_json::json;

const BOOT: &str = "boot-1";
const PAGE: &str = "/v1/screens/home";

/// A minimal `contract.v1.Screen` carrying `ttl_s = 60` (field 3, varint 60).
fn page_body() -> Body {
    Body(vec![0x18, 60])
}

/// What the core was handed, and what it answers with on its next step.
#[derive(Default)]
struct Tape {
    seen: Vec<Event>,
    effects: Vec<Effect>,
    view: Option<View>,
}

/// A core that decides nothing.
#[derive(Clone, Default)]
struct Fake {
    tape: Rc<RefCell<Tape>>,
}

impl Step for Fake {
    fn step(&mut self, input: CoreIn) -> CoreOut {
        let mut tape = self.tape.borrow_mut();
        tape.seen.extend(input.events);
        CoreOut {
            contract: WireDate::current(),
            tag: CoreOutTag::default(),
            effects: std::mem::take(&mut tape.effects),
            view: tape.view.take(),
            next_wake_ms: None,
            unsupported: Vec::new(),
        }
    }
}

fn config() -> Config {
    Config {
        boot_id: BOOT.to_string(),
        storage_bytes: 100_000,
        downloads_only: false,
    }
}

fn step(layer: &mut Layer<Fake>, mono_ms: u64, events: Vec<Event>) -> CoreOut {
    layer.step(CoreIn {
        contract: WireDate::current(),
        tag: CoreInTag::default(),
        now_ms: 1_793_836_800_000 + mono_ms,
        mono_ms,
        events,
    })
}

fn store_done(id: &str, value: Option<Body>, keys: &[&str]) -> Event {
    Event {
        id: Some(id.to_string()),
        body: EventBody::StoreDone {
            value,
            keys: keys.iter().map(|key| (*key).to_string()).collect(),
        },
    }
}

fn http_done(id: &str, status: u32, headers: &[(&str, &str)], body: Option<Body>) -> Event {
    Event {
        id: Some(id.to_string()),
        body: EventBody::HttpDone {
            status,
            headers: headers
                .iter()
                .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
                .collect(),
            body,
        },
    }
}

fn cacheable(id: &str, path: &str) -> Effect {
    Effect {
        id: id.to_string(),
        body: EffectBody::Http {
            method: HttpMethod::Get,
            path: path.to_string(),
            headers: BTreeMap::new(),
            body: None,
            deadline_ms: 60_000,
            class: HttpClass::Cacheable,
            to: BodyTarget::Core,
            scope: None,
        },
    }
}

/// One command batch the core hands down, encoded on the protobuf wire.
fn command(id: &str, scope: &str, ops: &[serde_json::Value]) -> Effect {
    let ops: Vec<CommandOp> = ops
        .iter()
        .map(|v| serde_json::from_value(v.clone()).expect("op"))
        .collect();
    let batch = CommandBatch { ops };
    Effect {
        id: id.to_string(),
        body: EffectBody::Http {
            method: HttpMethod::Post,
            path: "/v1/commands".to_string(),
            headers: BTreeMap::new(),
            body: Wire::Proto.write(&batch),
            deadline_ms: 60_000,
            class: HttpClass::Command,
            to: BodyTarget::Core,
            scope: Some(scope.to_string()),
        },
    }
}

/// One position op of this run, as the core would write it in a batch.
fn position_op(n: u64) -> serde_json::Value {
    position_at(n, n, 30)
}

/// A position op of this run on a named title, at a named second.
fn position_at(n: u64, title: u64, seconds: u32) -> serde_json::Value {
    json!({
        "op_id": format!("op-{n}"),
        "age_ms": 0,
        "command": "position",
        "title": format!("movie:{title}"),
        "position_s": seconds,
        "duration_s": 600,
    })
}

/// One list op of this run. Nothing re-sends a list change: there is no heartbeat for it.
fn list_op(n: u64) -> serde_json::Value {
    json!({
        "op_id": format!("op-{n}"),
        "age_ms": 0,
        "command": "list",
        "title": format!("movie:{n}"),
        "in_list": true,
    })
}

/// The bytes of the queue item this step wrote to the store.
fn queue_put(out: &CoreOut) -> Option<Vec<u8>> {
    out.effects.iter().find_map(|effect| match &effect.body {
        EffectBody::Store {
            op: StoreOp::Put,
            key: Some(key),
            value: Some(value),
        } if key.starts_with("qp/") => Some(value.0.clone()),
        _ => None,
    })
}

/// True when this step asked the store to delete this key.
fn deleted(out: &CoreOut, key: &str) -> bool {
    out.effects.iter().any(|effect| {
        matches!(
            &effect.body,
            EffectBody::Store { op: StoreOp::Delete, key: Some(held), .. } if held == key
        )
    })
}

/// The op_ids of the batch this layer sent, in order.
fn sent_op_ids(tape: &Rc<RefCell<Tape>>) -> Vec<String> {
    requests(tape)
        .iter()
        .find(|(method, path, _)| *method == HttpMethod::Post && path == "/v1/commands")
        .and_then(|(_, _, body)| body.as_ref())
        .and_then(|body| Wire::Proto.read::<CommandBatch>(body.as_bytes()))
        .map(|batch| batch.ops.into_iter().map(|op| op.op_id).collect())
        .unwrap_or_default()
}

/// Bytes one queue item takes in the store, measured from a layer with room to spare.
fn item_bytes(op: &serde_json::Value) -> u64 {
    let (mut layer, tape) = with_cap(100_000);
    tape.borrow_mut().effects = vec![command("m1", "u1/p1", std::slice::from_ref(op))];
    let out = step(&mut layer, 2_000, Vec::new());
    let bytes = queue_put(&out).expect("the op was written");
    bytes.len() as u64
}

/// True when this step wrote a queue item to the store.
fn wrote_queue_item(out: &CoreOut) -> bool {
    out.effects.iter().any(|effect| {
        matches!(
            &effect.body,
            EffectBody::Store { op: StoreOp::Put, key: Some(key), .. } if key.starts_with("qp/")
        )
    })
}

/// The ids the layer handed back no answer for.
fn no_answer(tape: &Rc<RefCell<Tape>>) -> Vec<String> {
    tape.borrow()
        .seen
        .iter()
        .filter_map(|event| match &event.body {
            EventBody::HttpFailed { .. } => event.id.clone(),
            _ => None,
        })
        .collect()
}

/// The id of the store effect for this key.
fn store_effect(out: &CoreOut, key: &str) -> String {
    out.effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Store {
                key: Some(held), ..
            } if held == key => Some(effect.id.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no store effect for {key}"))
}

/// The answer to the read of the list of downloads: none was ever kept. In a build that keeps no
/// downloads it is an answer nobody waits for.
fn list_of_downloads(out: &CoreOut) -> Event {
    let id = out.effects.iter().find_map(|effect| match &effect.body {
        EffectBody::Store { key: Some(key), .. } if key == "saved.pb" => Some(effect.id.as_str()),
        _ => None,
    });
    assert_eq!(id.is_some(), cfg!(feature = "saved"));
    store_done(id.unwrap_or("nobody"), None, &[])
}

/// The id of the store read of a key under this prefix.
fn store_read(out: &CoreOut, prefix: &str) -> String {
    out.effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Store {
                op: StoreOp::Get,
                key: Some(key),
                ..
            } if key.starts_with(prefix) => Some(effect.id.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no store read under {prefix}"))
}

fn header(out: &CoreOut, id: &str, name: &str) -> Option<String> {
    out.effects
        .iter()
        .find(|effect| effect.id == id)
        .and_then(|effect| match &effect.body {
            EffectBody::Http { headers, .. } => headers.get(name).cloned(),
            _ => None,
        })
}

/// Every prepared request the layer sent through the core.
fn requests(tape: &Rc<RefCell<Tape>>) -> Vec<(HttpMethod, String, Option<Body>)> {
    tape.borrow()
        .seen
        .iter()
        .filter_map(|event| match &event.body {
            EventBody::Action {
                action: Action::Request { method, path, body },
            } => Some((*method, path.clone(), body.clone())),
            _ => None,
        })
        .collect()
}

/// Every answer the layer handed back to the core.
fn answers(tape: &Rc<RefCell<Tape>>) -> Vec<(String, u32, Option<Body>)> {
    tape.borrow()
        .seen
        .iter()
        .filter_map(|event| match &event.body {
            EventBody::HttpDone { status, body, .. } => {
                Some((event.id.clone().unwrap_or_default(), *status, body.clone()))
            }
            _ => None,
        })
        .collect()
}

fn signed_in(scope: &str) -> View {
    View {
        session: Some(SessionView {
            state: SessionState::SignedIn,
            user_id: Some("u1".to_string()),
            email: None,
            expires_at_ms: None,
            profile: Some("p1".to_string()),
            scope: Some(scope.to_string()),
            ended: None,
        }),
        ..View::default()
    }
}

/// One kept position command of this scope, as the store held it.
fn kept(scope: &str) -> Body {
    let value: KeptCommand = serde_json::from_value(json!({
        "seq": 0,
        "scope": scope,
        "op": {
            "op_id": "run-1",
            "age_ms": 0,
            "command": "position",
            "title": "movie:7",
            "position_s": 30,
            "duration_s": 600,
        },
        "mono_ms": 500,
        "boot": BOOT,
    }))
    .expect("kept");
    Wire::Proto.write(&value).expect("encoded")
}

/// A layer that has read the store, with the kept queue and index it was given.
fn loaded(queue: &[&str], items: &[Body]) -> (Layer<Fake>, Rc<RefCell<Tape>>) {
    let fake = Fake::default();
    let tape = fake.tape.clone();
    let mut layer = Layer::new(fake, config());
    let out = step(&mut layer, 1_000, Vec::new());
    let list = store_effect(&out, "qp/");
    let index = store_effect(&out, "index.pb");
    let saved = list_of_downloads(&out);
    let out = step(
        &mut layer,
        1_100,
        vec![
            store_done(&list, None, queue),
            store_done(&index, None, &[]),
            saved,
        ],
    );
    for (key, item) in queue.iter().copied().zip(items.iter().cloned()) {
        let id = store_effect(&out, key);
        step(&mut layer, 1_200, vec![store_done(&id, Some(item), &[])]);
    }
    (layer, tape)
}

#[test]
fn c2_c19_ops_kept_for_a_profile_go_out_as_soon_as_that_profile_is_in_use() {
    let item = kept("u1/p1");
    let (mut layer, tape) = loaded(&["qp/0000000000000000"], &[item]);
    assert!(
        requests(&tape).is_empty(),
        "with no profile in use nothing can go out"
    );
    // the profile that owns the kept op comes into use
    tape.borrow_mut().view = Some(signed_in("u1/p1"));
    step(&mut layer, 2_000, Vec::new());
    let ids = sent_op_ids(&tape);
    assert!(
        ids.iter().any(|id| id == "run-1"),
        "the batch holds the kept op: {ids:?}"
    );
}

#[test]
fn c100_c122_a_kept_page_past_its_ttl_is_read_again_with_its_etag() {
    let (mut layer, tape) = loaded(&[], &[]);
    // the core asks for a page that may be kept
    tape.borrow_mut().effects = vec![cacheable("e9", PAGE)];
    let out = step(&mut layer, 2_000, Vec::new());
    assert_eq!(
        header(&out, "e9", "If-None-Match"),
        None,
        "nothing is kept yet"
    );
    // the answer carries an etag and a one minute ttl
    let out = step(
        &mut layer,
        2_100,
        vec![http_done(
            "e9",
            200,
            &[("ETag", "\"v1\"")],
            Some(page_body()),
        )],
    );
    assert!(
        !store_effect(&out, "index.pb").is_empty(),
        "the index is written, so the etag survives a restart"
    );
    // past the ttl the same page is asked for again
    tape.borrow_mut().effects = vec![cacheable("e10", PAGE)];
    let out = step(&mut layer, 62_101, Vec::new());
    assert_eq!(
        header(&out, "e10", "If-None-Match").as_deref(),
        Some("\"v1\""),
        "the server cannot answer 304 without being told what is held"
    );
    // a 304 serves the kept body, which only works because the etag went out
    let out = step(&mut layer, 62_102, vec![http_done("e10", 304, &[], None)]);
    let read = store_read(&out, "cp/");
    step(
        &mut layer,
        62_103,
        vec![store_done(&read, Some(page_body()), &[])],
    );
    assert!(
        answers(&tape).iter().any(|(id, status, body)| id == "e10"
            && *status == 200
            && body.as_ref() == Some(&page_body())),
        "the kept body answers the request: {:?}",
        answers(&tape)
    );
}

/// A layer whose store holds this many bytes, with the first store reads already answered.
fn with_cap(bytes: u64) -> (Layer<Fake>, Rc<RefCell<Tape>>) {
    let fake = Fake::default();
    let tape = fake.tape.clone();
    let mut layer = Layer::new(
        fake,
        Config {
            boot_id: BOOT.to_string(),
            storage_bytes: bytes,
            downloads_only: false,
        },
    );
    let out = step(&mut layer, 1_000, Vec::new());
    let list = store_effect(&out, "qp/");
    let index = store_effect(&out, "index.pb");
    let saved = list_of_downloads(&out);
    step(
        &mut layer,
        1_100,
        vec![
            store_done(&list, None, &[]),
            store_done(&index, None, &[]),
            saved,
        ],
    );
    (layer, tape)
}

#[test]
fn c2_h20_an_op_with_no_room_in_the_store_is_refused_and_does_not_wait_in_the_queue() {
    let (mut layer, tape) = with_cap(200);
    let mut persisted: Vec<u64> = Vec::new();
    for n in 1..=8 {
        let id = format!("e{n}");
        tape.borrow_mut().effects = vec![command(&id, "u1/p1", &[position_op(n)])];
        let out = step(&mut layer, 2_000 + n, Vec::new());
        let written = wrote_queue_item(&out);
        let taken = answers(&tape)
            .iter()
            .any(|(answered, status, _)| *answered == id && *status == 202);
        assert_eq!(
            written,
            taken,
            "op-{n} is written and taken, or neither: {:?}",
            answers(&tape)
        );
        if written {
            persisted.push(n);
        } else {
            assert!(no_answer(&tape).contains(&id), "the refusal is reported");
        }
    }
    assert!(!persisted.is_empty(), "the cap fits some ops");
    assert!(persisted.len() < 8, "a full store refuses the rest");

    // What goes out is exactly what the store holds, so no unpersisted op sits in the queue
    // counting as nothing against the cap.
    tape.borrow_mut().view = Some(signed_in("u1/p1"));
    step(&mut layer, 9_000, Vec::new());
    let ids = sent_op_ids(&tape);
    for n in 1..=8 {
        assert_eq!(
            ids.contains(&format!("op-{n}")),
            persisted.contains(&n),
            "op-{n} goes out only if it was kept: {ids:?}"
        );
    }
}

#[test]
fn c2_h20_a_refused_position_leaves_the_one_it_would_have_replaced_in_the_store() {
    // The store holds exactly one op. A newer position of the same title is longer, so
    // it is refused even after the older one's bytes are credited back. Nothing may be deleted:
    // the op that is still in the queue is the only copy of that position anywhere.
    let first = position_at(1, 7, 30);
    let (mut layer, tape) = with_cap(item_bytes(&first));
    tape.borrow_mut().effects = vec![command("e1", "u1/p1", &[first])];
    let out = step(&mut layer, 2_000, Vec::new());
    let key = String::from("qp/0000000000000000");
    assert!(queue_put(&out).is_some(), "the first position is written");

    tape.borrow_mut().effects = vec![command("e2", "u1/p1", &[position_at(2, 7, 3_000)])];
    let out = step(&mut layer, 2_100, Vec::new());
    assert!(
        queue_put(&out).is_none(),
        "there is no room for the newer one"
    );
    assert!(
        !deleted(&out, &key),
        "the position still in the queue keeps its store key: {:?}",
        out.effects
    );
    assert!(
        no_answer(&tape).contains(&String::from("e2")),
        "the refusal is reported"
    );

    tape.borrow_mut().view = Some(signed_in("u1/p1"));
    step(&mut layer, 9_000, Vec::new());
    let ids = sent_op_ids(&tape);
    assert!(
        ids.contains(&String::from("op-1")),
        "the kept position goes out: {ids:?}"
    );
    assert!(
        !ids.contains(&String::from("op-2")),
        "the refused one does not: {ids:?}"
    );
}

#[test]
fn c2_h20_one_refused_op_fails_the_answer_for_the_whole_batch() {
    // One answer per batch, so a batch where one op is refused is answered as taken by none.
    // The ops that did fit stay queued and go out, which is what this pins: the core logs every
    // op of this batch as dropped while the first is in fact kept and will be applied.
    let (mut layer, tape) = with_cap(item_bytes(&position_op(1)));
    tape.borrow_mut().effects = vec![command("e1", "u1/p1", &[position_op(1), position_op(2)])];
    let out = step(&mut layer, 2_000, Vec::new());
    assert!(queue_put(&out).is_some(), "the first op fits");
    assert!(
        answers(&tape)
            .iter()
            .all(|(id, status, _)| !(id == "e1" && *status == 202)),
        "a batch with a refused op is not answered as taken: {:?}",
        answers(&tape)
    );
    assert!(no_answer(&tape).contains(&String::from("e1")));

    tape.borrow_mut().view = Some(signed_in("u1/p1"));
    step(&mut layer, 9_000, Vec::new());
    let ids = sent_op_ids(&tape);
    assert!(
        ids.contains(&String::from("op-1")),
        "the op that fit goes out: {ids:?}"
    );
    assert!(
        !ids.contains(&String::from("op-2")),
        "the refused one does not: {ids:?}"
    );
}

#[test]
fn c2_h20_a_command_nothing_resends_is_held_for_the_session_when_the_store_is_full() {
    // A full store must not lose what a device with no layer at all would have delivered. A
    // position is refused, because the next heartbeat carries a newer one; a list change is sent
    // once and nothing re-sends it, so it is held for this session, written nowhere, counted
    // nowhere, and gone on the next start.
    let (mut layer, tape) = with_cap(item_bytes(&position_op(1)));
    tape.borrow_mut().effects = vec![command("e1", "u1/p1", &[position_op(1)])];
    step(&mut layer, 2_000, Vec::new());

    tape.borrow_mut().effects = vec![command("e2", "u1/p1", &[list_op(2)])];
    let out = step(&mut layer, 2_100, Vec::new());
    assert!(
        queue_put(&out).is_none(),
        "there is no room to write it: {:?}",
        out.effects
    );
    assert!(
        answers(&tape)
            .iter()
            .any(|(id, status, _)| id == "e2" && *status == 202),
        "it is taken, because it will go out: {:?}",
        answers(&tape)
    );
    assert!(!no_answer(&tape).contains(&String::from("e2")));

    tape.borrow_mut().view = Some(signed_in("u1/p1"));
    step(&mut layer, 9_000, Vec::new());
    let ids = sent_op_ids(&tape);
    assert!(
        ids.contains(&String::from("op-2")),
        "the list change goes out: {ids:?}"
    );
}

#[test]
fn c2_h20_ops_held_for_the_session_are_capped_so_a_full_store_is_not_unbounded_memory() {
    let (mut layer, tape) = with_cap(item_bytes(&position_op(1)));
    tape.borrow_mut().effects = vec![command("e0", "u1/p1", &[position_op(1)])];
    step(&mut layer, 2_000, Vec::new());
    for n in 1..=SESSION_MAX as u64 {
        let id = format!("e{n}");
        tape.borrow_mut().effects = vec![command(&id, "u1/p1", &[list_op(100 + n)])];
        step(&mut layer, 3_000 + n, Vec::new());
        assert!(!no_answer(&tape).contains(&id), "op {n} is held");
    }
    let last = String::from("e-over");
    tape.borrow_mut().effects = vec![command(&last, "u1/p1", &[list_op(999)])];
    step(&mut layer, 4_000, Vec::new());
    assert!(
        no_answer(&tape).contains(&last),
        "past the cap the op is refused rather than held"
    );
}

#[cfg(not(feature = "saved"))]
#[test]
fn downloads_only_without_saved_feature_starts_ready_instead_of_hanging_in_loading() {
    let fake = Fake::default();
    let tape = fake.tape.clone();
    tape.borrow_mut().effects = vec![Effect {
        id: String::from("e1"),
        body: EffectBody::Http {
            method: HttpMethod::Get,
            path: String::from("/v1/hello"),
            headers: BTreeMap::new(),
            body: None,
            deadline_ms: 10_000,
            class: HttpClass::Plain,
            to: BodyTarget::Core,
            scope: None,
        },
    }];
    let mut layer = Layer::new(
        fake,
        Config {
            downloads_only: true,
            ..config()
        },
    );
    let out = step(&mut layer, 1_000, Vec::new());
    assert_eq!(
        out.effects.len(),
        1,
        "without saved support there is nothing to load, so the core must step immediately: {:?}",
        out.effects
    );
}

/// The id the layer gave its last request to this path.
fn asked(tape: &Rc<RefCell<Tape>>, wanted: &str) -> String {
    let tape = tape.borrow();
    let found = tape.seen.iter().rev().find(|event| {
        matches!(&event.body, EventBody::Action { action: Action::Request { path, .. } }
            if path == wanted)
    });
    found.and_then(|event| event.id.clone()).expect("asked")
}

/// The core drops a batch of the profile that was left. The layer keeps its ops and sends them
/// when that profile is in use again, and only then.
#[test]
fn a_batch_cut_off_by_a_switch_waits_for_its_own_profile() {
    let (mut layer, tape) = loaded(&["qp/0000000000000000"], &[kept("u1/p1")]);
    tape.borrow_mut().view = Some(signed_in("u1/p1"));
    step(&mut layer, 2_000, Vec::new());
    assert_eq!(sent_op_ids(&tape), ["run-1"]);

    tape.borrow_mut().seen.clear();
    tape.borrow_mut().view = Some(signed_in("u1/p2"));
    step(&mut layer, 3_000, Vec::new());
    step(&mut layer, 60_000, Vec::new());
    assert!(sent_op_ids(&tape).is_empty(), "not to another profile");

    tape.borrow_mut().view = Some(signed_in("u1/p1"));
    step(&mut layer, 61_000, Vec::new());
    assert_eq!(sent_op_ids(&tape), ["run-1"]);
}

/// Changes and pages asked for before a switch may be answered after it, for the new profile.
#[test]
fn an_answer_that_comes_after_a_switch_is_not_kept_for_the_profile_before() {
    let (mut layer, tape) = loaded(&[], &[]);
    tape.borrow_mut().view = Some(signed_in("u1/p1"));
    step(&mut layer, 2_000, Vec::new());
    let changes = asked(&tape, "/v1/changes");
    let mut page = cacheable("e1", PAGE);
    if let EffectBody::Http { scope, .. } = &mut page.body {
        *scope = Some("u1/p1".to_string());
    }
    tape.borrow_mut().effects = vec![page.clone()];
    step(&mut layer, 2_100, Vec::new());

    tape.borrow_mut().view = Some(signed_in("u1/p2"));
    step(&mut layer, 3_000, Vec::new());
    let late = Changes {
        cursor: contract::screen::Cursor("99".to_string()),
        changes: Vec::new(),
        has_more: false,
    };
    let late = [
        http_done(&changes, 200, &[], Wire::Proto.write(&late)),
        http_done("e1", 200, &[], Some(page_body())),
    ];
    let out = step(&mut layer, 3_100, late.to_vec());
    let wrote = |effect: &Effect| matches!(&effect.body, EffectBody::Store { .. });
    assert!(!out.effects.iter().any(wrote), "{:?}", out.effects);

    // The first profile starts where it was, and its page is asked for again.
    tape.borrow_mut().seen.clear();
    tape.borrow_mut().view = Some(signed_in("u1/p1"));
    step(&mut layer, 4_000, Vec::new());
    asked(&tape, "/v1/changes");
    if let EffectBody::Http { .. } = &page.body {
        page.id = "e2".to_string();
    }
    tape.borrow_mut().effects = vec![page];
    let out = step(&mut layer, 4_100, Vec::new());
    assert!(out.effects.iter().any(|effect| effect.id == "e2"));
}

/// The server took nothing: the batch was meant for a profile the session is not in. Its ops wait
/// for that profile, and no try is made while another one is in use.
#[test]
fn a_batch_the_server_has_for_another_profile_is_kept_for_its_own() {
    let (mut layer, tape) = loaded(&["qp/0000000000000000"], &[kept("u1/p1")]);
    tape.borrow_mut().view = Some(signed_in("u1/p1"));
    step(&mut layer, 2_000, Vec::new());
    let id = asked(&tape, "/v1/commands");
    let conflict: contract::error::ErrorBody = serde_json::from_value(json!({
        "code": "conflict", "label": "error.try_again", "build": "b"
    }))
    .unwrap();
    let conflict = http_done(&id, 409, &[], Wire::Proto.write(&conflict));
    let out = step(&mut layer, 3_000, vec![conflict]);
    assert!(!deleted(&out, "qp/0000000000000000"));
    tape.borrow_mut().seen.clear();
    step(&mut layer, 90_000, Vec::new());
    assert!(
        sent_op_ids(&tape).is_empty(),
        "again and again to the wrong one"
    );
    tape.borrow_mut().view = Some(signed_in("u1/p2"));
    step(&mut layer, 91_000, Vec::new());
    tape.borrow_mut().view = Some(signed_in("u1/p1"));
    step(&mut layer, 92_000, Vec::new());
    assert_eq!(sent_op_ids(&tape), ["run-1"]);
}
