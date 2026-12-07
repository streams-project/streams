//! After decision 82 D7, the offline layer and core keep state exclusively as protobuf
//! (`session.pb`, `index.pb`, `qp/`, `cp/`) and never touch the retired JSON keys.

use std::collections::BTreeMap;

use contract::Body;
use contract::core_msg::{CoreConfig, CoreIn, CoreInTag, CoreOut, EffectBody, Event, EventBody};
use contract::kept::{KeptCommand, KeptSession};
use contract::version::WireDate;
use contract_proto::convert::ProtoWire as _;
use core_rules::Step as _;
use offline::Machine;
use serde_json::json;

const COMMAND: &str = r#"{"seq":0,"scope":"u1/p1","op":{"op_id":"run-1","command":"list","title":"movie:550","in_list":true},"mono_ms":5,"boot":"boot-1"}"#;
const SESSION: &str =
    r#"{"refresh_token":"rt","user_id":"u1","email":"a@b.example","profile":"p1"}"#;

fn config() -> CoreConfig {
    serde_json::from_value(json!({
        "app": "kept", "class": "web", "contract": WireDate::current(), "form": "desktop",
        "mode": "local", "os": "test", "seed": "00112233445566778899aabbccddeeff",
        "type": "core_config", "version": "1.0.0",
        "layer": {"boot_id": "boot-1", "storage_bytes": 1_000_000},
    }))
    .unwrap()
}

/// Step until nothing is left to answer, performing every store and secret effect,
/// and return all store/secret keys requested.
fn settle(
    machine: &mut Machine,
    store: &mut BTreeMap<String, Body>,
    secrets: &mut BTreeMap<String, Body>,
) -> Vec<String> {
    let mut touched = Vec::new();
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
                    touched.push(format!("store:{key}"));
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
                    touched.push(format!("secret:{name}"));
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
            return touched;
        }
    }
    panic!("the machine never settled");
}

#[test]
fn a_protobuf_machine_restores_pb_state_and_never_reads_retired_json_keys() {
    let session: KeptSession = serde_json::from_str(SESSION).unwrap();
    let command: KeptCommand = serde_json::from_str(COMMAND).unwrap();
    let mut secrets = BTreeMap::from([(
        "session.pb".to_string(),
        Body(session.encode_proto().unwrap()),
    )]);
    let mut store = BTreeMap::from([(
        "qp/0000000000000000".to_string(),
        Body(command.encode_proto().unwrap()),
    )]);
    let mut machine = Machine::open(config()).unwrap();
    let touched = settle(&mut machine, &mut store, &mut secrets);

    assert!(
        !touched.iter().any(|k| matches!(
            k.as_str(),
            "secret:session" | "store:q/" | "store:index"
        )),
        "retired JSON keys must not be touched after D7: {touched:?}"
    );
    assert!(secrets.contains_key("session.pb"));
    let kept = store
        .get("qp/0000000000000000")
        .expect("the protobuf command stays queued while offline");
    let decoded = KeptCommand::decode_proto(kept.as_bytes()).unwrap();
    assert_eq!(decoded.op, command.op);
}
