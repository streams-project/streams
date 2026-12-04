//! `core_open_proto`, called as a C host calls it: the handle carries contract.v1 protobuf, and a
//! JSON handle beside it is untouched. Only in builds with the `proto` feature.
#![cfg(feature = "proto")]

use std::ptr;

use bridge_c::{
    BAD_MESSAGE, CoreHandle, OK, core_close, core_free, core_open, core_open_proto, core_step,
};
use contract::core_msg::{CoreConfig, CoreIn, CoreOut, EffectBody};
use contract_proto::convert::ProtoWire as _;

const CONFIG: &str = r#"{"app":"sample-web","class":"web","contract":"2026-11-05","form":"desktop","mode":"local","os":"sample-os","seed":"00112233445566778899aabbccddeeff","type":"core_config","version":"1.0.0"}"#;
const LAYERED: &str = r#"{"app":"sample-web","class":"web","contract":"2026-11-05","form":"desktop","layer":{"boot_id":"boot-0","storage_bytes":1000},"mode":"local","os":"sample-os","seed":"00112233445566778899aabbccddeeff","type":"core_config","version":"1.0.0"}"#;
const FIRST: &str =
    r#"{"contract":"2026-11-05","events":[],"mono_ms":0,"now_ms":1000,"type":"core_in"}"#;

fn config_bytes(text: &str) -> Vec<u8> {
    let config: CoreConfig = serde_json::from_str(text).unwrap();
    config.encode_proto().unwrap()
}

fn first_bytes() -> Vec<u8> {
    let input: CoreIn = serde_json::from_str(FIRST).unwrap();
    input.encode_proto().unwrap()
}

fn open_proto(bytes: &[u8]) -> *mut CoreHandle {
    // SAFETY: the pointer and length come from one slice.
    unsafe { core_open_proto(bytes.as_ptr(), bytes.len()) }
}

fn step(handle: *mut CoreHandle, input: &[u8]) -> (i32, Vec<u8>) {
    let mut out: *mut u8 = ptr::null_mut();
    let mut len = 0;
    // SAFETY: the pointer and length come from one slice, and both out pointers are live.
    let status = unsafe {
        core_step(
            handle,
            input.as_ptr(),
            input.len(),
            &raw mut out,
            &raw mut len,
        )
    };
    if out.is_null() {
        return (status, Vec::new());
    }
    // SAFETY: the bridge wrote a live buffer of this length, and it goes back once.
    unsafe {
        let bytes = std::slice::from_raw_parts(out, len).to_vec();
        core_free(out, len);
        (status, bytes)
    }
}

fn close(handle: *mut CoreHandle) {
    // SAFETY: the handle came from an open function and is closed once.
    unsafe { core_close(handle) };
}

#[test]
fn a_protobuf_handle_answers_what_a_json_handle_does_and_asks_for_protobuf() {
    let by_proto = open_proto(&config_bytes(CONFIG));
    assert!(!by_proto.is_null());
    // SAFETY: the pointer and length come from one slice.
    let by_json = unsafe { core_open(CONFIG.as_ptr(), CONFIG.len()) };
    let (status, bytes) = step(by_proto, &first_bytes());
    assert_eq!(status, OK);
    let (json_status, text) = step(by_json, FIRST.as_bytes());
    assert_eq!(json_status, OK);
    let from_json: CoreOut = serde_json::from_slice(&text).unwrap();
    let mut from_proto = CoreOut::decode_proto(&bytes).unwrap();
    // Decision 82: a protobuf handle asks for protobuf answers.
    // It also keeps its session under its own name (D1b).
    let mut asked = 0;
    for effect in &mut from_proto.effects {
        match &mut effect.body {
            EffectBody::Http { headers, .. } => {
                assert_eq!(
                    headers.remove("Accept").as_deref(),
                    Some("application/x-protobuf")
                );
                asked += 1;
            }
            EffectBody::Secret { name, .. } if name == "session.pb" => {
                *name = "session".to_string();
            }
            _ => {}
        }
    }
    assert!(asked > 0, "the first step asks for hello");
    assert_eq!(from_proto, from_json);
    close(by_proto);
    close(by_json);
}

#[test]
fn a_protobuf_handle_refuses_json_and_a_json_handle_refuses_protobuf() {
    let by_proto = open_proto(&config_bytes(CONFIG));
    assert_eq!(step(by_proto, FIRST.as_bytes()).0, BAD_MESSAGE);
    assert_eq!(step(by_proto, &first_bytes()).0, OK);
    close(by_proto);
    // SAFETY: the pointer and length come from one slice.
    let by_json = unsafe { core_open(CONFIG.as_ptr(), CONFIG.len()) };
    assert_eq!(step(by_json, &first_bytes()).0, BAD_MESSAGE);
    close(by_json);
}

#[test]
fn bytes_that_are_no_config_give_no_handle() {
    assert!(open_proto(b"not a config").is_null());
    assert!(open_proto(CONFIG.as_bytes()).is_null());
    assert!(open_proto(&[]).is_null());
}

#[cfg(feature = "layer")]
#[test]
fn a_layer_in_the_protobuf_config_turns_the_layer_on() {
    let handle = open_proto(&config_bytes(LAYERED));
    let (status, bytes) = step(handle, &first_bytes());
    assert_eq!(status, OK);
    let out = CoreOut::decode_proto(&bytes).unwrap();
    assert!(
        out.effects
            .iter()
            .any(|effect| matches!(effect.body, EffectBody::Store { .. }))
    );
    close(handle);
}
