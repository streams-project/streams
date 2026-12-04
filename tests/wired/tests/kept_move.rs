//! A device that moves from a JSON core to a protobuf core keeps what matters (decision 82, D1b).
//!
//! The store is filled the way a JSON build of the offline layer left it: one queued command, an
//! index and the page body it names. A protobuf handle opened on that store must keep the command
//! (written again as protobuf under its own prefix, the JSON copy deleted) and drop the kept page
//! and its index, which are only copies. Nothing here needs a server: every http request is
//! answered as offline.

use std::collections::BTreeMap;

use contract::Body;
use contract::core_msg::{CoreConfig, CoreIn, CoreInTag, CoreOut, EffectBody, Event, EventBody};
use contract::kept::KeptCommand;
use contract::version::WireDate;
use contract_proto::convert::ProtoWire as _;
use core_rules::{Step as _, Wire};
use offline::Machine;
use serde_json::json;

const COMMAND: &str = r#"{"seq":0,"scope":"u1/p1","op":{"op_id":"run-1","command":"list","title":"movie:550","in_list":true},"mono_ms":5,"boot":"boot-1"}"#;
const SESSION: &str =
    r#"{"refresh_token":"rt","user_id":"u1","email":"a@b.example","profile":"p1"}"#;
const INDEX: &str = r#"{"entries":{"|/v1/nav":{"store_key":"c/0000000000000000","ttl_ms":60000,"stored_mono":9,"boot":"boot-1","bytes":12,"seq":0}},"next":1}"#;

fn config() -> CoreConfig {
    serde_json::from_value(json!({
        "app": "kept", "class": "web", "contract": WireDate::current(), "form": "desktop",
        "mode": "local", "os": "test", "seed": "00112233445566778899aabbccddeeff",
        "type": "core_config", "version": "1.0.0",
        "layer": {"boot_id": "boot-1", "storage_bytes": 1_000_000},
    }))
    .unwrap()
}

/// Step until nothing is left to answer, performing every store and secret effect.
fn settle(
    machine: &mut Machine,
    store: &mut BTreeMap<String, Body>,
    secrets: &mut BTreeMap<String, Body>,
) {
    let mut events = Vec::new();
    for round in 0..64_u64 {
        let out: CoreOut = machine.step(CoreIn {
            contract: WireDate::current(),
            tag: CoreInTag::default(),
            now_ms: 1_793_836_800_000 + round,
            mono_ms: 100 + round,
            events,
        });
        events = Vec::new();
        for effect in out.effects {
            let body = match effect.body {
                EffectBody::Store { op, key, value } => {
                    let key = key.unwrap_or_default();
                    match serde_json::to_value(op).unwrap().as_str().unwrap() {
                        "get" => EventBody::StoreDone {
                            value: store.get(&key).cloned(),
                            keys: Vec::new(),
                        },
                        "put" => {
                            store.insert(key, value.unwrap_or_default());
                            EventBody::StoreDone {
                                value: None,
                                keys: Vec::new(),
                            }
                        }
                        "delete" => {
                            store.remove(&key);
                            EventBody::StoreDone {
                                value: None,
                                keys: Vec::new(),
                            }
                        }
                        _ => EventBody::StoreDone {
                            value: None,
                            keys: store
                                .keys()
                                .filter(|held| held.starts_with(&key))
                                .cloned()
                                .collect(),
                        },
                    }
                }
                EffectBody::Secret { op, name, value } => {
                    match serde_json::to_value(op).unwrap().as_str().unwrap() {
                        "get" => EventBody::SecretDone {
                            value: secrets.get(&name).cloned(),
                        },
                        "put" => {
                            secrets.insert(name, value.unwrap_or_default());
                            EventBody::SecretDone { value: None }
                        }
                        _ => {
                            secrets.remove(&name);
                            EventBody::SecretDone { value: None }
                        }
                    }
                }
                EffectBody::Http { .. } => EventBody::HttpFailed {
                    reason: contract::core_msg::NoAnswerReason::Offline,
                },
                _ => continue,
            };
            events.push(Event {
                id: Some(effect.id),
                body,
            });
        }
        if events.is_empty() {
            return;
        }
    }
    panic!("the machine never settled");
}

/// The store and the secrets as a JSON build left them, signed in as the queue's owner. A device
/// that is signed out drops everything it kept, so the session must be there for the queue to be.
fn left_by_json() -> (BTreeMap<String, Body>, BTreeMap<String, Body>) {
    let secrets = BTreeMap::from([("session".to_string(), Body::from(SESSION))]);
    let store = BTreeMap::from([
        ("q/0000000000000000".to_string(), Body::from(COMMAND)),
        ("index".to_string(), Body::from(INDEX)),
        (
            "c/0000000000000000".to_string(),
            Body::from(r#"{"ttl_s":60}"#),
        ),
    ]);
    (store, secrets)
}

#[test]
fn a_protobuf_handle_keeps_a_queued_command_and_drops_the_json_copies() {
    let (mut store, mut secrets) = left_by_json();
    let mut machine = Machine::open_with(config(), Wire::Proto).unwrap();
    settle(&mut machine, &mut store, &mut secrets);
    assert!(
        !secrets.contains_key("session"),
        "the JSON session is deleted"
    );
    assert!(
        secrets.contains_key("session.pb"),
        "and kept again as protobuf"
    );

    let keys: Vec<&String> = store.keys().collect();
    assert!(
        !store.contains_key("q/0000000000000000"),
        "the JSON command is deleted: {keys:?}"
    );
    assert!(
        !store.contains_key("index"),
        "the JSON index is deleted: {keys:?}"
    );
    assert!(
        !store.contains_key("c/0000000000000000"),
        "the JSON page is deleted: {keys:?}"
    );
    let moved = store
        .get("qp/0000000000000000")
        .unwrap_or_else(|| panic!("the command is kept under its protobuf key: {keys:?}"));
    let again = KeptCommand::decode_proto(moved.as_bytes()).expect("a protobuf command");
    let before: KeptCommand = serde_json::from_str(COMMAND).unwrap();
    assert_eq!(again.op, before.op);
    assert_eq!(again.seq, before.seq);
    assert_eq!(again.scope, before.scope);
}

#[test]
fn a_json_handle_leaves_what_a_json_build_kept_where_it_was() {
    let (mut store, mut secrets) = left_by_json();
    let mut machine = Machine::open_with(config(), Wire::Json).unwrap();
    settle(&mut machine, &mut store, &mut secrets);
    assert!(secrets.contains_key("session"));
    assert_eq!(
        store.get("q/0000000000000000").and_then(Body::as_text),
        Some(COMMAND)
    );
    assert!(store.contains_key("index"));
    assert!(store.contains_key("c/0000000000000000"));
    assert!(!store.keys().any(|key| key.starts_with("qp/")));
}
