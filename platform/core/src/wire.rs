//! The wire a handle speaks: `contract.v1` protobuf everywhere (decision 82, D7).
//!
//! Offline calls this seam and never names a prost type directly.

use alloc::vec::Vec;
use contract::Body;
use contract_proto::convert::ProtoWire;

/// Media type of a protobuf body.
pub const PROTOBUF: &str = "application/x-protobuf";

/// The wire of one handle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wire {
    /// `contract.v1` protobuf.
    #[default]
    Proto,
}

/// A contract value that can travel on the protobuf wire.
pub trait Wired: ProtoWire {}
impl<T: ProtoWire> Wired for T {}

impl Wire {
    /// Media type of a body on this wire.
    #[must_use]
    pub const fn media(self) -> &'static str {
        match self {
            Self::Proto => PROTOBUF,
        }
    }

    /// Write a value. `None` when it cannot be written on this wire (protobuf has no number for
    /// an `Unknown` word).
    #[must_use]
    pub fn write<T: Wired>(self, value: &T) -> Option<Body> {
        match self {
            Self::Proto => value.encode_proto().ok().map(Body),
        }
    }

    /// Read a value. `None` when the bytes are not a valid contract message. Runs the generated
    /// validator so invalid payloads are refused.
    #[must_use]
    pub fn read<T: Wired>(self, bytes: &[u8]) -> Option<T> {
        match self {
            Self::Proto => T::decode_proto(bytes).ok(),
        }
    }

    /// Seconds a page stays good, read from the page itself by field number.
    #[must_use]
    pub fn ttl_s(self, response: &str, bytes: &[u8]) -> u32 {
        match self {
            Self::Proto => contract_proto::ttl::ttl_s(response, bytes).unwrap_or(0),
        }
    }

    /// Name of the secret that keeps the session.
    #[must_use]
    pub const fn session_secret(self) -> &'static str {
        match self {
            Self::Proto => "session.pb",
        }
    }

    /// Store key of the offline layer's index.
    #[must_use]
    pub const fn index_key(self) -> &'static str {
        match self {
            Self::Proto => "index.pb",
        }
    }

    /// Prefix of the offline layer's queued commands in the store.
    #[must_use]
    pub const fn queue_prefix(self) -> &'static str {
        match self {
            Self::Proto => "qp/",
        }
    }

    /// Prefix of the offline layer's kept page bodies in the store.
    #[must_use]
    pub const fn body_prefix(self) -> &'static str {
        match self {
            Self::Proto => "cp/",
        }
    }

    /// No earlier wire remains after D7 removed JSON.
    #[must_use]
    pub const fn earlier(self) -> Option<Self> {
        match self {
            Self::Proto => None,
        }
    }

    /// The bytes of a body, for a hash that only this core computes.
    #[must_use]
    pub fn bytes_of<T: Wired>(self, value: &T) -> Vec<u8> {
        self.write(value).map(|body| body.0).unwrap_or_default()
    }
}
