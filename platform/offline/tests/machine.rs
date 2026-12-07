//! The config a host gives `core_open` picks the layer. The core reads none of it.

use contract::core_msg::{CoreConfig, CoreIn, CoreInTag, EffectBody};
use contract::version::WIRE_VERSION;
use contract_proto::convert::ProtoWire as _;
use core_rules::proto::read_config;
use core_rules::{BadMessage, Core, Step};
use offline::Machine;
use serde_json::{Value, json};

fn config() -> Value {
    json!({
        "contract": "2026-11-05",
        "type": "core_config",
        "class": "web",
        "form": "desktop",
        "mode": "local",
        "app": "sample-web",
        "version": "1.0.0",
        "os": "sample-os",
        "seed": "00112233445566778899aabbccddeeff",
    })
}

fn parse_config(value: Value) -> CoreConfig {
    serde_json::from_value(value).unwrap()
}

fn first_step<S: Step>(machine: &mut S) -> Vec<&'static str> {
    let out = machine.step(CoreIn {
        contract: serde_json::from_value(json!(WIRE_VERSION)).unwrap(),
        tag: CoreInTag::CoreIn,
        now_ms: 1_000,
        mono_ms: 1_000,
        events: Vec::new(),
    });
    out.effects
        .iter()
        .map(|effect| match effect.body {
            EffectBody::Store { .. } => "store",
            EffectBody::Secret { .. } => "secret",
            EffectBody::Http { .. } => "http",
            _ => "other",
        })
        .collect()
}

#[test]
fn no_layer_key_runs_the_core_alone_and_uses_no_store() {
    let mut machine = Machine::open(parse_config(config())).unwrap();
    assert!(matches!(machine, Machine::Alone(_)));
    assert!(!first_step(&mut machine).contains(&"store"));
}

#[test]
fn a_layer_key_wraps_the_core_and_the_first_step_reads_the_store() {
    let mut start = config();
    start["layer"] = json!({"boot_id": "boot-1", "storage_bytes": 1_000});
    let mut machine = Machine::open(parse_config(start)).unwrap();
    assert!(matches!(machine, Machine::Layered(_)));
    assert!(first_step(&mut machine).contains(&"store"));
}

#[test]
fn the_core_opens_the_same_with_the_layer_key_present() {
    let plain = config();
    let mut start = plain.clone();
    start["layer"] = json!({"boot_id": "boot-1", "storage_bytes": 1_000});
    let mut alone = Core::open(parse_config(plain)).unwrap();
    let mut with_key = Core::open(parse_config(start)).unwrap();
    assert_eq!(first_step(&mut alone), first_step(&mut with_key));
}

#[test]
fn a_bad_seed_or_corrupt_protobuf_refuses_the_open() {
    let mut start = config();
    start["seed"] = json!("short");
    assert!(matches!(
        Machine::open(parse_config(start)),
        Err(BadMessage)
    ));
    assert!(matches!(read_config(b"not protobuf"), Err(BadMessage)));
}

#[test]
fn a_protobuf_config_opens_what_the_typed_config_opens() {
    let mut start = config();
    start["layer"] = json!({"boot_id": "boot-1", "storage_bytes": 1_000});
    let typed_cfg = parse_config(start);
    let pb = typed_cfg.encode_proto().unwrap();
    let from_pb = read_config(&pb).unwrap();
    let mut typed = Machine::open(typed_cfg).unwrap();
    let mut by_proto = Machine::open(from_pb).unwrap();
    assert!(matches!(typed, Machine::Layered(_)));
    assert!(matches!(by_proto, Machine::Layered(_)));
    assert_eq!(first_step(&mut typed), first_step(&mut by_proto));
}
