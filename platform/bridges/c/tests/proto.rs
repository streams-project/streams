//! ABI 2 `core_open` speaks `contract.v1` protobuf exclusively and refuses JSON.

use std::ptr;

use bridge_c::{BAD_MESSAGE, CoreHandle, OK, core_close, core_free, core_open, core_step};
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

fn open(bytes: &[u8]) -> *mut CoreHandle {
    // SAFETY: the pointer and length come from one slice.
    unsafe { core_open(bytes.as_ptr(), bytes.len()) }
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
    // SAFETY: the handle came from core_open and is closed once.
    unsafe { core_close(handle) };
}

#[test]
fn a_protobuf_handle_asks_for_protobuf_and_uses_pb_secret_names() {
    let handle = open(&config_bytes(CONFIG));
    assert!(!handle.is_null());
    let (status, bytes) = step(handle, &first_bytes());
    assert_eq!(status, OK);
    let out = CoreOut::decode_proto(&bytes).unwrap();
    let mut asked = 0;
    let mut saw_session = false;
    for effect in &out.effects {
        match &effect.body {
            EffectBody::Http { headers, .. } => {
                assert_eq!(
                    headers.get("Accept").map(String::as_str),
                    Some("application/x-protobuf")
                );
                asked += 1;
            }
            EffectBody::Secret { name, .. } if name == "session.pb" => {
                saw_session = true;
            }
            _ => {}
        }
    }
    assert!(asked > 0, "the first step asks for hello");
    assert!(saw_session, "the first step reads session.pb");
    close(handle);
}

#[test]
fn a_protobuf_handle_refuses_json() {
    let handle = open(&config_bytes(CONFIG));
    assert_eq!(step(handle, FIRST.as_bytes()).0, BAD_MESSAGE);
    assert_eq!(step(handle, &first_bytes()).0, OK);
    close(handle);
}

#[test]
fn bytes_that_are_no_config_give_no_handle() {
    assert!(open(b"not a config").is_null());
    assert!(open(CONFIG.as_bytes()).is_null());
    assert!(open(&[]).is_null());
}

#[cfg(feature = "layer")]
#[test]
fn a_layer_in_the_protobuf_config_turns_the_layer_on() {
    let handle = open(&config_bytes(LAYERED));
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
