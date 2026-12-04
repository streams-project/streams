//! The wire a handle speaks, and the one place a body is written or read (decision 82).
//!
//! A handle opened with [`crate::Core::open_proto`] (or [`Wire::Proto`]) speaks protobuf
//! everywhere: the step boundary, `Accept` and `Content-Type` on every request it makes, and every
//! body it writes or reads. A JSON handle behaves exactly as it did before. `Proto` exists only
//! with the `proto` feature, so a JSON-only build carries no protobuf code at all.
//!
//! Offline calls this seam and never names a prost type: offline cannot depend on
//! `contract-proto`, because the wasm module links offline and must stay JSON-only.

use alloc::vec::Vec;
use contract::Body;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Media type of a protobuf body.
pub const PROTOBUF: &str = "application/x-protobuf";
/// Media type of a JSON body.
pub const JSON: &str = "application/json";

/// The wire of one handle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wire {
    /// JSON, as every handle spoke before decision 82.
    #[default]
    Json,
    /// `contract.v1` protobuf.
    #[cfg(feature = "proto")]
    Proto,
}

/// A contract value that can travel on either wire this build has.
#[cfg(feature = "proto")]
pub trait Wired: Serialize + DeserializeOwned + contract_proto::convert::ProtoWire {}
#[cfg(feature = "proto")]
impl<T: Serialize + DeserializeOwned + contract_proto::convert::ProtoWire> Wired for T {}

/// A contract value that can travel on either wire this build has.
#[cfg(not(feature = "proto"))]
pub trait Wired: Serialize + DeserializeOwned {}
#[cfg(not(feature = "proto"))]
impl<T: Serialize + DeserializeOwned> Wired for T {}

impl Wire {
    /// Media type of a body on this wire.
    #[must_use]
    pub const fn media(self) -> &'static str {
        match self {
            Self::Json => JSON,
            #[cfg(feature = "proto")]
            Self::Proto => PROTOBUF,
        }
    }

    /// Write a value. `None` when it cannot be written on this wire (protobuf has no number for
    /// an `Unknown` word).
    #[must_use]
    pub fn write<T: Wired>(self, value: &T) -> Option<Body> {
        match self {
            Self::Json => serde_json::to_vec(value).ok().map(Body),
            #[cfg(feature = "proto")]
            Self::Proto => value.encode_proto().ok().map(Body),
        }
    }

    /// Read a value. `None` when the bytes are not one, on this wire. A protobuf read runs the
    /// generated validator, so it refuses what the JSON read refuses.
    #[must_use]
    pub fn read<T: Wired>(self, bytes: &[u8]) -> Option<T> {
        match self {
            // `from_str` and not `from_slice`: every other JSON read in the core is `from_str`, and
            // a second reader per type costs the wasm module about 25 KB.
            Self::Json => core::str::from_utf8(bytes)
                .ok()
                .and_then(|text| serde_json::from_str(text).ok()),
            #[cfg(feature = "proto")]
            Self::Proto => T::decode_proto(bytes).ok(),
        }
    }

    /// Seconds a page stays good, read from the page itself. `response` is the route table's name
    /// of the answer's type (`contract::api::Route::response`). Zero when the page carries none.
    #[must_use]
    pub fn ttl_s(self, response: &str, bytes: &[u8]) -> u32 {
        match self {
            Self::Json => {
                let _ = response;
                core::str::from_utf8(bytes)
                    .ok()
                    .and_then(|text| serde_json::from_str::<Ttl>(text).ok())
                    .map_or(0, |ttl| ttl.ttl_s)
            }
            #[cfg(feature = "proto")]
            Self::Proto => contract_proto::ttl::ttl_s(response, bytes).unwrap_or(0),
        }
    }

    /// The bytes of a body, for a hash that only this core computes.
    #[must_use]
    pub fn bytes_of<T: Wired>(self, value: &T) -> Vec<u8> {
        self.write(value).map(|body| body.0).unwrap_or_default()
    }
}

/// Any page's `ttl_s`, with every other field ignored. JSON only: protobuf has no view that
/// ignores a field by name, so the protobuf read goes by field number.
#[derive(serde::Deserialize)]
struct Ttl {
    #[serde(default)]
    ttl_s: u32,
}
