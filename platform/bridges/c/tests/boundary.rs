//! The six ABI 2 functions, called as a C host calls them (protobuf only). Covers H110 H112.

use std::ptr;

use bridge_c::{
    ABI, BAD_CALL, BAD_MESSAGE, CoreHandle, OK, core_abi, core_alloc, core_close, core_free,
    core_open, core_step,
};
use contract::core_msg::{CoreConfig, CoreIn, CoreOut, EffectBody};
use contract_proto::convert::ProtoWire as _;

const CONFIG: &str = r#"{"app":"sample-web","class":"web","contract":"2026-11-05","form":"desktop","mode":"local","os":"sample-os","seed":"00112233445566778899aabbccddeeff","type":"core_config","version":"1.0.0"}"#;
const LAYERED: &str = r#"{"app":"sample-web","class":"web","contract":"2026-11-05","form":"desktop","layer":{"boot_id":"boot-0","storage_bytes":1000},"mode":"local","os":"sample-os","seed":"00112233445566778899aabbccddeeff","type":"core_config","version":"1.0.0"}"#;
const FIRST: &str =
    r#"{"contract":"2026-11-05","events":[],"mono_ms":0,"now_ms":1000,"type":"core_in"}"#;
const SECOND: &str =
    r#"{"contract":"2026-11-05","events":[],"mono_ms":5,"now_ms":1005,"type":"core_in"}"#;

fn cfg_pb(text: &str) -> Vec<u8> {
    serde_json::from_str::<CoreConfig>(text)
        .unwrap()
        .encode_proto()
        .unwrap()
}

fn in_pb(text: &str) -> Vec<u8> {
    serde_json::from_str::<CoreIn>(text)
        .unwrap()
        .encode_proto()
        .unwrap()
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
fn h110_the_abi_number_is_two_and_a_step_gives_a_protobuf_core_out_message() {
    assert_eq!(core_abi(), ABI);
    assert_eq!(ABI, 2);
    let handle = open(&cfg_pb(CONFIG));
    assert!(!handle.is_null());
    let (status, bytes) = step(handle, &in_pb(FIRST));
    assert_eq!(status, OK);
    let out = CoreOut::decode_proto(&bytes).unwrap();
    assert_eq!(out.contract.as_str(), "2026-11-05");
    close(handle);
}

#[test]
fn a_config_that_does_not_read_gives_no_handle() {
    assert!(open(b"not proto").is_null());
    assert!(open(CONFIG.as_bytes()).is_null());
    assert!(open(&[0xff, 0xfe]).is_null());
    assert!(open(b"").is_null());
    // SAFETY: a null pointer with a length is refused before it is read.
    assert!(unsafe { core_open(ptr::null(), 4) }.is_null());
}

#[test]
fn a_message_that_does_not_read_changes_nothing() {
    let run = |garbage: bool| {
        let handle = open(&cfg_pb(CONFIG));
        let mut seen = vec![step(handle, &in_pb(FIRST))];
        if garbage {
            assert_eq!(step(handle, b"{").0, BAD_MESSAGE);
            assert_eq!(step(handle, FIRST.as_bytes()).0, BAD_MESSAGE);
            assert_eq!(step(handle, &[0xff]).0, BAD_MESSAGE);
            assert_eq!(step(handle, b"").0, BAD_MESSAGE);
        }
        seen.push(step(handle, &in_pb(SECOND)));
        close(handle);
        seen
    };
    assert_eq!(run(false), run(true));
}

#[test]
fn h112_a_null_handle_or_out_pointer_is_a_bad_call_and_never_reads_them() {
    let mut out: *mut u8 = ptr::null_mut();
    let mut len = 0;
    let input = in_pb(FIRST);
    let handle = open(&cfg_pb(CONFIG));
    // SAFETY: each call hands a null that the bridge checks before any read.
    unsafe {
        assert_eq!(
            core_step(
                ptr::null_mut(),
                input.as_ptr(),
                input.len(),
                &raw mut out,
                &raw mut len
            ),
            BAD_CALL
        );
        assert_eq!(
            core_step(
                handle,
                input.as_ptr(),
                input.len(),
                ptr::null_mut(),
                &raw mut len
            ),
            BAD_CALL
        );
        assert_eq!(
            core_step(
                handle,
                input.as_ptr(),
                input.len(),
                &raw mut out,
                ptr::null_mut()
            ),
            BAD_CALL
        );
        assert_eq!(
            core_step(handle, ptr::null(), 3, &raw mut out, &raw mut len),
            BAD_CALL
        );
    }
    close(handle);
}

#[test]
fn nothing_to_free_or_close_is_a_no_op() {
    // SAFETY: nulls are checked first, and the zero length buffer came from core_alloc.
    unsafe {
        core_free(ptr::null_mut(), 0);
        core_close(ptr::null_mut());
        let empty = core_alloc(0);
        assert!(!empty.is_null());
        core_free(empty, 0);
    }
}

#[test]
fn the_allocator_gives_room_a_host_can_fill_and_refuses_a_size_it_cannot_give() {
    let size = 70_000;
    let bytes = core_alloc(size);
    assert!(!bytes.is_null());
    // SAFETY: the buffer has this length and goes back once.
    unsafe {
        ptr::write_bytes(bytes, 7, size);
        core_free(bytes, size);
    }
    assert!(core_alloc(usize::MAX).is_null());
}

#[test]
fn two_handles_run_apart() {
    let one = open(&cfg_pb(CONFIG));
    let two = open(&cfg_pb(CONFIG));
    assert_eq!(step(one, &in_pb(FIRST)), step(two, &in_pb(FIRST)));
    assert_eq!(step(one, &in_pb(SECOND)), step(two, &in_pb(SECOND)));
    close(one);
    close(two);
}

#[cfg(feature = "layer")]
#[test]
fn a_layer_key_turns_the_layer_on_and_the_first_effect_reads_the_store() {
    let handle = open(&cfg_pb(LAYERED));
    let (status, bytes) = step(handle, &in_pb(FIRST));
    assert_eq!(status, OK);
    let out = CoreOut::decode_proto(&bytes).unwrap();
    assert!(
        out.effects
            .iter()
            .any(|effect| matches!(effect.body, EffectBody::Store { .. }))
    );
    close(handle);
}

#[cfg(not(feature = "layer"))]
#[test]
fn a_build_with_the_layer_left_out_runs_the_core_alone_with_a_layer_key() {
    let handle = open(&cfg_pb(LAYERED));
    let (status, bytes) = step(handle, &in_pb(FIRST));
    assert_eq!(status, OK);
    let out = CoreOut::decode_proto(&bytes).unwrap();
    assert!(
        !out.effects
            .iter()
            .any(|effect| matches!(effect.body, EffectBody::Store { .. }))
    );
    close(handle);
}
