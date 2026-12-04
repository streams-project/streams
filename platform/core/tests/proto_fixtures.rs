//! Every contract fixture a core can be handed decides the same on both wires.
//!
//! Only built with `--features proto`. For each valid `CoreConfig` fixture, a core
//! opened from its JSON and a core opened from its protobuf bytes (bodies kept on JSON, so
//! only the step boundary's codec differs) take the same
//! first step and then the same fixture input: every `CoreIn` fixture, every `Event`
//! fixture inside a `CoreIn`, and every `Action` fixture inside an action event. The
//! answers are compared as `contract.v1.CoreOut` values, so a difference anywhere in
//! effects, view, wake or unsupported fails.
#![cfg(feature = "proto")]

use std::fs;
use std::path::{Path, PathBuf};

use contract::core_msg::{Action, CoreConfig, CoreIn, CoreOut, Event, EventBody};
use contract::version::WIRE_VERSION;
use contract_proto::contract as p;
use contract_proto::convert::ProtoWire;
use contract_proto::prost::Message as _;
use platform_core::proto::{read_config, step_proto};
use platform_core::{BadMessage, Core, Wire, step_json};
use serde_json::json;

fn valid() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../contract/fixtures/2026-11-05/valid")
}

fn fixtures(prefix: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = fs::read_dir(valid())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&format!("{prefix}.")))
        })
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, fs::read_to_string(&path).unwrap())
        })
        .collect();
    found.sort();
    assert!(
        !found.is_empty(),
        "no {prefix} fixtures in {}",
        valid().display()
    );
    found
}

fn empty_in(mono_ms: u64) -> CoreIn {
    serde_json::from_value(json!({
        "contract": WIRE_VERSION, "type": "core_in",
        "now_ms": 1_793_836_800_000_u64 + mono_ms, "mono_ms": mono_ms, "events": [],
    }))
    .unwrap()
}

fn with_events(events: Vec<Event>) -> CoreIn {
    let mut input = empty_in(1);
    input.events = events;
    input
}

/// The JSON answer read back into the core's out message and written to the schema.
fn json_answer(core: &mut Core, input: &CoreIn) -> p::CoreOut {
    let text = step_json(core, &serde_json::to_string(input).unwrap()).unwrap();
    let out: CoreOut = serde_json::from_str(&text).unwrap();
    out.to_proto().unwrap()
}

fn proto_answer(core: &mut Core, input: &CoreIn) -> Result<p::CoreOut, BadMessage> {
    let bytes = step_proto(core, &input.encode_proto().unwrap())?;
    Ok(p::CoreOut::decode(bytes.as_slice()).unwrap())
}

/// Two cores from the same config, one per wire, after the same first step.
fn pair(config_json: &str) -> (Core, Core) {
    let config: CoreConfig = serde_json::from_str(config_json).unwrap();
    let mut by_json = Core::open_json(config_json).unwrap();
    // The step boundary alone: both cores keep JSON bodies, so only the codec at the boundary
    // differs. What a protobuf handle does with its bodies is `tests/wire.rs`.
    let read = read_config(&config.encode_proto().unwrap()).unwrap();
    assert_eq!(read, config, "the config reads back as it was written");
    let mut by_proto = Core::open_with(read, Wire::Json).unwrap();
    let first = empty_in(0);
    assert_eq!(
        json_answer(&mut by_json, &first),
        proto_answer(&mut by_proto, &first).unwrap(),
        "the first step differs"
    );
    (by_json, by_proto)
}

fn same(name: &str, config: &str, input: &CoreIn) {
    let (mut by_json, mut by_proto) = pair(config);
    let from_json = json_answer(&mut by_json, input);
    let from_proto = proto_answer(&mut by_proto, input)
        .unwrap_or_else(|_| panic!("{name}: the protobuf path refused what JSON read"));
    assert_eq!(
        from_json, from_proto,
        "{name}: the two wires decided differently"
    );
}

#[test]
fn a_protobuf_config_opens_the_same_core_as_its_json() {
    for (_, config) in fixtures("CoreConfig") {
        pair(&config);
    }
}

#[test]
fn every_core_in_fixture_decides_the_same_on_both_wires() {
    for (_, config) in fixtures("CoreConfig") {
        for (name, text) in fixtures("CoreIn") {
            let input: CoreIn = serde_json::from_str(&text).unwrap();
            same(&name, &config, &input);
        }
    }
}

#[test]
fn every_event_fixture_decides_the_same_on_both_wires() {
    for (_, config) in fixtures("CoreConfig") {
        for (name, text) in fixtures("Event") {
            let event: Event = serde_json::from_str(&text).unwrap();
            same(&name, &config, &with_events(vec![event]));
        }
    }
}

#[test]
fn every_action_fixture_decides_the_same_on_both_wires() {
    for (_, config) in fixtures("CoreConfig") {
        for (name, text) in fixtures("Action") {
            let action: Action = serde_json::from_str(&text).unwrap();
            let event = Event {
                id: Some("a1".to_string()),
                body: EventBody::Action { action },
            };
            same(&name, &config, &with_events(vec![event]));
        }
    }
}

#[test]
fn a_config_that_is_not_protobuf_or_has_a_short_seed_opens_nothing() {
    assert!(Core::open_proto(b"not a message at all").is_err());
    assert!(Core::open_proto(&p::CoreConfig::default().encode_to_vec()).is_err());
    let (_, text) = fixtures("CoreConfig").remove(0);
    let mut config: CoreConfig = serde_json::from_str(&text).unwrap();
    config.seed = "0011".to_string();
    assert!(Core::open_proto(&config.encode_proto().unwrap()).is_err());
}
