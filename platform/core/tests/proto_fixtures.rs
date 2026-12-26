//! Every contract fixture a core can be handed decides identically between typed `Step::step`
//! and the protobuf byte boundary (`Core::open_proto` + `step_proto`).

use std::fs;
use std::path::{Path, PathBuf};

use contract::core_msg::{Action, CoreConfig, CoreIn, Event, EventBody};
use contract::version::WIRE_VERSION;
use contract_proto::contract as p;
use contract_proto::convert::ProtoWire;
use contract_proto::prost::Message as _;
use platform_core::proto::{read_config, step_proto};
use platform_core::{BadMessage, Core, Step};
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

fn typed_answer(core: &mut Core, input: &CoreIn) -> p::CoreOut {
    core.step(input.clone()).to_proto().unwrap()
}

fn proto_answer(core: &mut Core, input: &CoreIn) -> Result<p::CoreOut, BadMessage> {
    let bytes = step_proto(core, &input.encode_proto().unwrap())?;
    Ok(p::CoreOut::decode(bytes.as_slice()).unwrap())
}

fn pair(config_json: &str) -> (Core, Core) {
    let config: CoreConfig = serde_json::from_str(config_json).unwrap();
    let mut by_typed = Core::open(config.clone()).unwrap();
    let pb = config.encode_proto().unwrap();
    let read = read_config(&pb).unwrap();
    assert_eq!(read, config, "the config reads back as it was written");
    let mut by_proto = Core::open_proto(&pb).unwrap();
    let first = empty_in(0);
    assert_eq!(
        typed_answer(&mut by_typed, &first),
        proto_answer(&mut by_proto, &first).unwrap(),
        "the first step differs"
    );
    (by_typed, by_proto)
}

fn same(name: &str, config: &str, input: &CoreIn) {
    let (mut by_typed, mut by_proto) = pair(config);
    let from_typed = typed_answer(&mut by_typed, input);
    let from_proto = proto_answer(&mut by_proto, input)
        .unwrap_or_else(|_| panic!("{name}: step_proto refused valid fixture"));
    assert_eq!(
        from_typed, from_proto,
        "{name}: typed and protobuf steps decided differently"
    );
}

#[test]
fn every_core_config_and_core_in_fixture_matches() {
    let configs = fixtures("CoreConfig");
    let ins = fixtures("CoreIn");
    for (cname, ctext) in &configs {
        for (iname, itext) in &ins {
            let input: CoreIn = serde_json::from_str(itext).unwrap();
            same(&format!("{cname} x {iname}"), ctext, &input);
        }
    }
}

#[test]
fn every_event_fixture_matches() {
    let (_, ctext) = fixtures("CoreConfig").into_iter().next().unwrap();
    for (name, text) in fixtures("Event") {
        let event: Event = serde_json::from_str(&text).unwrap();
        same(&name, &ctext, &with_events(vec![event]));
    }
}

#[test]
fn every_action_fixture_matches() {
    let (_, ctext) = fixtures("CoreConfig").into_iter().next().unwrap();
    for (name, text) in fixtures("Action") {
        let action: Action = serde_json::from_str(&text).unwrap();
        let event = Event {
            id: Some("a1".to_string()),
            body: EventBody::Action { action },
        };
        same(&name, &ctext, &with_events(vec![event]));
    }
}

#[test]
fn bad_protobuf_configs_are_refused() {
    assert!(Core::open_proto(b"not a message at all").is_err());
    assert!(Core::open_proto(&p::CoreConfig::default().encode_to_vec()).is_err());
    let (_, ctext) = fixtures("CoreConfig").into_iter().next().unwrap();
    let mut config: CoreConfig = serde_json::from_str(&ctext).unwrap();
    config.seed = "short".to_string();
    assert!(Core::open_proto(&config.encode_proto().unwrap()).is_err());
}
