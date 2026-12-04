//! The C functions: six that carry JSON, and `core_open_proto`, which opens a handle that carries
//! `contract.v1` protobuf instead (Step 5 P2a). They carry bytes and hold no rules.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::{ptr, slice, str};

#[cfg(not(feature = "layer"))]
use core_rules::Core as Machine;
#[cfg(feature = "proto")]
use core_rules::proto::{read_in, write_out};
use core_rules::{Step, step_json};
#[cfg(feature = "layer")]
use offline::Machine;

/// The number `core_abi` gives. It stays frozen; what changes lives inside the messages.
pub const ABI: u32 = 1;
/// The step ran and the out pointers hold its message.
pub const OK: i32 = 0;
/// The in message did not read. Nothing changed.
pub const BAD_MESSAGE: i32 = 1;
/// The core panicked, now or earlier. Close this handle and open a new one.
pub const PANICKED: i32 = 2;
/// A pointer was null where one is needed. Nothing changed.
pub const BAD_CALL: i32 = 3;

/// Why a step gave no message.
enum Fail {
    /// The in message did not read. The core never saw it.
    Unread,
    /// The step ran and its answer could not be written. The core has moved on, so the host is
    /// told what a panic tells it: close this handle and open a new one.
    #[cfg_attr(not(feature = "proto"), allow(dead_code))]
    Lost,
}

/// The wire a handle speaks, chosen once by the function that opened it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wire {
    Json,
    #[cfg(feature = "proto")]
    Proto,
}

/// One running core. Opaque to a host.
pub struct CoreHandle {
    machine: Machine,
    wire: Wire,
    broken: bool,
}

/// Bytes at a host's pointer. A null pointer reads as empty only with a length of 0.
unsafe fn bytes_at<'a>(at: *const u8, len: usize) -> Option<&'a [u8]> {
    if len == 0 {
        return Some(&[]);
    }
    // SAFETY: the host promises `len` readable bytes at a pointer that is not null.
    (!at.is_null()).then(|| unsafe { slice::from_raw_parts(at, len) })
}

fn step_bytes<S: Step>(
    stepper: &mut S,
    wire: Wire,
    broken: &mut bool,
    input: &[u8],
) -> Result<Box<[u8]>, i32> {
    if *broken {
        return Err(PANICKED);
    }
    let step = || match wire {
        Wire::Json => {
            let text = str::from_utf8(input).map_err(|_| Fail::Unread)?;
            step_json(stepper, text)
                .map(String::into_bytes)
                .map_err(|_| Fail::Unread)
        }
        // Read, step and write apart: an answer that cannot be written comes after the step ran,
        // so it is not "nothing changed".
        #[cfg(feature = "proto")]
        Wire::Proto => {
            let read = read_in(input).map_err(|_| Fail::Unread)?;
            write_out(&stepper.step(read)).map_err(|_| Fail::Lost)
        }
    };
    match catch_unwind(AssertUnwindSafe(step)) {
        Ok(Ok(output)) => Ok(output.into_boxed_slice()),
        Ok(Err(Fail::Unread)) => Err(BAD_MESSAGE),
        Ok(Err(Fail::Lost)) | Err(_) => {
            *broken = true;
            Err(PANICKED)
        }
    }
}

/// The ABI number.
#[unsafe(no_mangle)]
pub extern "C" fn core_abi() -> u32 {
    ABI
}

/// Room for `len` bytes, or null when there is none.
#[unsafe(no_mangle)]
pub extern "C" fn core_alloc(len: usize) -> *mut u8 {
    let mut bytes: Vec<u8> = Vec::new();
    if bytes.try_reserve_exact(len).is_err() {
        return ptr::null_mut();
    }
    bytes.resize(len, 0);
    Box::into_raw(bytes.into_boxed_slice()).cast()
}

/// Give back bytes from `core_alloc` or `core_step`.
///
/// # Safety
/// `ptr` and `len` are one such buffer, given back once, or `ptr` is null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn core_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        // SAFETY: this buffer began as a boxed slice of this length.
        drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(ptr, len)) });
    }
}

/// Open a core from a config, or null when it does not read.
///
/// # Safety
/// `cfg_ptr` holds `cfg_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn core_open(cfg_ptr: *const u8, cfg_len: usize) -> *mut CoreHandle {
    // SAFETY: passed on from this function's own promise.
    let Some(bytes) = (unsafe { bytes_at(cfg_ptr, cfg_len) }) else {
        return ptr::null_mut();
    };
    let Ok(text) = str::from_utf8(bytes) else {
        return ptr::null_mut();
    };
    handle_of(catch_unwind(|| Machine::open_json(text)), Wire::Json)
}

fn handle_of(
    opened: std::thread::Result<Result<Machine, core_rules::BadMessage>>,
    wire: Wire,
) -> *mut CoreHandle {
    match opened {
        Ok(Ok(machine)) => Box::into_raw(Box::new(CoreHandle {
            machine,
            wire,
            broken: false,
        })),
        _ => ptr::null_mut(),
    }
}

/// Open a core from `contract.v1.CoreConfig` bytes, or null when they do not read. The handle's
/// steps then carry `contract.v1.CoreIn` and `contract.v1.CoreOut` bytes. Only in builds with the
/// `proto` feature.
///
/// # Safety
/// `cfg_ptr` holds `cfg_len` readable bytes.
#[cfg(feature = "proto")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn core_open_proto(cfg_ptr: *const u8, cfg_len: usize) -> *mut CoreHandle {
    // SAFETY: passed on from this function's own promise.
    let Some(bytes) = (unsafe { bytes_at(cfg_ptr, cfg_len) }) else {
        return ptr::null_mut();
    };
    let opened = catch_unwind(|| {
        core_rules::proto::read_config(bytes)
            .and_then(|config| Machine::open_with(config, core_rules::Wire::Proto))
    });
    handle_of(opened, Wire::Proto)
}

/// One step. On `OK` the out pointers hold a message for `core_free`, otherwise null and 0.
///
/// # Safety
/// `handle` came from `core_open` and is open. `in_ptr` holds `in_len` readable bytes. The out
/// pointers can be written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn core_step(
    handle: *mut CoreHandle,
    in_ptr: *const u8,
    in_len: usize,
    out_ptr_out: *mut *mut u8,
    out_len_out: *mut usize,
) -> i32 {
    if handle.is_null() || out_ptr_out.is_null() || out_len_out.is_null() {
        return BAD_CALL;
    }
    // SAFETY: passed on from this function's own promise, and the pointers are not null.
    let (open, input) = unsafe {
        out_ptr_out.write(ptr::null_mut());
        out_len_out.write(0);
        (&mut *handle, bytes_at(in_ptr, in_len))
    };
    let Some(input) = input else {
        return BAD_CALL;
    };
    match step_bytes(&mut open.machine, open.wire, &mut open.broken, input) {
        Ok(output) => {
            let len = output.len();
            // SAFETY: both out pointers were checked above.
            unsafe {
                out_ptr_out.write(Box::into_raw(output).cast());
                out_len_out.write(len);
            }
            OK
        }
        Err(status) => status,
    }
}

/// Close a core.
///
/// # Safety
/// `handle` came from `core_open`, closed once, or is null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn core_close(handle: *mut CoreHandle) {
    if !handle.is_null() {
        // SAFETY: the handle began as this box. A panic in a drop must not cross the boundary.
        let _ = catch_unwind(AssertUnwindSafe(|| drop(unsafe { Box::from_raw(handle) })));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::core_msg::{CoreIn, CoreOut};

    const IN: &[u8] =
        br#"{"contract":"2026-11-05","type":"core_in","now_ms":0,"mono_ms":0,"events":[]}"#;

    /// Stands in for a fault in the core.
    struct Bomb;

    impl Step for Bomb {
        fn step(&mut self, _: CoreIn) -> CoreOut {
            panic!("planted");
        }
    }

    #[test]
    fn h112_a_panic_comes_back_as_a_status_and_the_handle_stays_refused() {
        let mut broken = false;
        assert_eq!(
            step_bytes(&mut Bomb, Wire::Json, &mut broken, IN).err(),
            Some(PANICKED)
        );
        assert!(broken);
        assert_eq!(
            step_bytes(&mut Bomb, Wire::Json, &mut broken, IN).err(),
            Some(PANICKED)
        );
    }

    /// Answers with an effect no wire has a number for.
    #[cfg(feature = "proto")]
    struct Unwritable;

    #[cfg(feature = "proto")]
    impl Step for Unwritable {
        fn step(&mut self, input: CoreIn) -> CoreOut {
            let mut out: CoreOut =
                serde_json::from_str(r#"{"contract":"2026-11-05","type":"core_out","effects":[]}"#)
                    .unwrap();
            out.contract = input.contract;
            out.effects.push(contract::core_msg::Effect {
                id: "e1".to_string(),
                body: contract::core_msg::EffectBody::Unknown,
            });
            out
        }
    }

    #[cfg(feature = "proto")]
    #[test]
    fn an_answer_that_cannot_be_written_after_the_step_breaks_the_handle() {
        use contract_proto::convert::ProtoWire as _;
        let input: CoreIn = serde_json::from_slice(IN).unwrap();
        let bytes = input.encode_proto().unwrap();
        let mut broken = false;
        let lost = step_bytes(&mut Unwritable, Wire::Proto, &mut broken, &bytes).err();
        assert_eq!(lost, Some(PANICKED));
        assert!(broken);
        let mut broken = false;
        let unread = step_bytes(&mut Unwritable, Wire::Proto, &mut broken, b"junk").err();
        assert_eq!(unread, Some(BAD_MESSAGE));
        assert!(!broken);
    }

    #[test]
    fn a_message_that_does_not_read_never_reaches_the_core() {
        let mut broken = false;
        let bad = step_bytes(&mut Bomb, Wire::Json, &mut broken, b"{").err();
        assert_eq!(bad, Some(BAD_MESSAGE));
        assert!(!broken);
    }
}
