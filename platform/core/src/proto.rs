//! The step boundary on the binary wire, behind the off-by-default `proto` feature.
//!
//! `step_proto` reads a `contract.v1.CoreIn` and writes a `contract.v1.CoreOut`, and
//! `Core::open_proto` reads a `contract.v1.CoreConfig`. The conversions are
//! `contract-proto`'s (`convert`, Step 5 P1): every message read runs the generated
//! validator, and every value with a fallible constructor (`TitleKey`, `WireDate`)
//! is built through it, so the refusals here are the refusals of the JSON path.
//! This file replaced 953 hand-written lines that duplicated those conversions.
//!
//! What still differs from the JSON boundary, on purpose:
//!
//!   * A domain value holding a word with no wire number cannot be written. An out
//!     message carrying one is refused (`BadMessage`) after the step has run, where
//!     JSON writes the word `unknown`. `DeviceClass::Unknown` is the exception: it
//!     is written as `UNSPECIFIED` (0). The only such values reach the core from a
//!     server's `Hello`.
//!   * A protobuf handle also asks for and sends protobuf bodies (decision 82, `crate::wire`).
//!     Kept values are still JSON text until D1b (`.tmp/step5-protobuf-spec.md`).

use alloc::string::String;
use alloc::vec::Vec;

use contract::core_msg::{CoreConfig, CoreIn, CoreOut};
use contract_proto::contract as p;
use contract_proto::convert::ProtoWire as _;
use contract_proto::prost::Message as _;

use crate::{BadMessage, Core, Step};

/// Step with contract message bytes in and contract message bytes out.
///
/// The same decisions as [`crate::step_json`], over the schema in
/// `platform/contract-proto` instead of over JSON.
///
/// # Errors
/// Bytes that are not a valid `contract.v1.CoreIn` (state unchanged), or an out
/// message carrying a word the schema has no number for (the step has run).
pub fn step_proto<S: Step>(stepper: &mut S, input: &[u8]) -> Result<Vec<u8>, BadMessage> {
    write_out(&stepper.step(read_in(input)?))
}

/// Read a `contract.v1.CoreIn`. A bridge reads, steps and writes apart, so it can tell a message
/// that did not read (nothing changed) from an answer that could not be written (the step ran).
///
/// # Errors
/// Bytes that are not a valid `contract.v1.CoreIn`.
pub fn read_in(input: &[u8]) -> Result<CoreIn, BadMessage> {
    CoreIn::decode_proto(input).map_err(|_| BadMessage)
}

/// Write a `contract.v1.CoreOut`.
///
/// # Errors
/// An out message carrying a word the schema has no number for.
pub fn write_out(out: &CoreOut) -> Result<Vec<u8>, BadMessage> {
    out.encode_proto().map_err(|_| BadMessage)
}

impl Core {
    /// Start from a `contract.v1.CoreConfig`.
    ///
    /// # Errors
    /// Bytes that are not a valid config, or a bad seed.
    pub fn open_proto(start: &[u8]) -> Result<Self, BadMessage> {
        Self::open_with(read_config(start)?, crate::Wire::Proto)
    }
}

/// Read a `contract.v1.CoreConfig`, for a host or layer that opens from protobuf.
///
/// # Errors
/// Bytes that are not a valid config.
pub fn read_config(start: &[u8]) -> Result<CoreConfig, BadMessage> {
    CoreConfig::decode_proto(start).map_err(|_| BadMessage)
}

/// The whole generated validator, run over the in message alone.
///
/// Not called by [`step_proto`], whose conversions already run it. It stays so the
/// byte cost of the validator can be measured on its own (`platform/core/size`).
///
/// # Errors
/// Any rule the schema declares.
pub fn check_in(input: &[u8]) -> Result<(), BadMessage> {
    let wire = p::CoreIn::decode(input).map_err(|_| BadMessage)?;
    contract_proto::validate::core_in(&wire).map_err(|_| BadMessage)
}

/// Write an out message as `contract.v1.CoreOut` bytes, for a test or a host that
/// holds both paths.
///
/// # Errors
/// An out message carrying a word the schema has no number for.
pub fn out_to_bytes(out: CoreOut) -> Result<Vec<u8>, BadMessage> {
    write_out(&out)
}

/// Read back a `contract.v1.CoreOut`, for a test or a host that holds both paths.
///
/// # Errors
/// Bytes that are not a `contract.v1.CoreOut`.
pub fn out_from_bytes(bytes: &[u8]) -> Result<p::CoreOut, BadMessage> {
    p::CoreOut::decode(bytes).map_err(|_| BadMessage)
}

/// Write a `contract.v1.CoreIn` for a test or a host that holds both paths.
#[must_use]
pub fn in_to_bytes(contract: &str, now_ms: u64, mono_ms: u64, events: Vec<p::Event>) -> Vec<u8> {
    let digits: String = contract.chars().filter(char::is_ascii_digit).collect();
    p::CoreIn {
        contract: Some(p::ContractDate {
            ymd: digits.parse::<u64>().ok(),
        }),
        now_ms: Some(now_ms),
        mono_ms: Some(mono_ms),
        events,
    }
    .encode_to_vec()
}
