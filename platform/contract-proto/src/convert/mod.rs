//! Pure `no_std` bidirectional conversions between `contract` domain types and
//! `contract.v1` protobuf wire types.
//!
//! Every `from_proto` runs the generated validator in [`crate::validate`] first so
//! field constraints declared in `.proto` remain the single source of truth.

use alloc::vec::Vec;
use core::fmt;

use prost::Message;

use crate::rules::Refused;

/// Media type for binary protobuf payloads across server, finder, and core routes.
pub const PROTOBUF_MEDIA_TYPE: &str = "application/x-protobuf";

/// Why a protobuf wire message could not be converted to or from a `contract` domain value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConvertError {
    /// Bytes did not decode as the target protobuf message.
    Decode,
    /// A generated schema constraint failed.
    Refused(Refused),
    /// A wire value violated a domain invariant (such as an `UNSPECIFIED = 0` enum or
    /// malformed date/key).
    InvalidField(&'static str),
    /// A domain value held an `Unknown` enum or union variant that has no wire number.
    UnknownEnum(&'static str),
}

impl fmt::Display for ConvertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Decode => f.write_str("invalid protobuf bytes"),
            Self::Refused(refused) => {
                write!(
                    f,
                    "schema rule {:?} refused {}",
                    refused.rule(),
                    refused.path()
                )
            }
            Self::InvalidField(field) => write!(f, "invalid field {field}"),
            Self::UnknownEnum(kind) => write!(f, "cannot encode unknown {kind} variant"),
        }
    }
}

impl core::error::Error for ConvertError {}

impl From<Refused> for ConvertError {
    fn from(refused: Refused) -> Self {
        Self::Refused(refused)
    }
}

/// Bidirectional protobuf wire codec for a `contract` domain type.
pub trait ProtoWire: Sized {
    /// Generated `prost` wire struct for this domain type.
    type Proto: Message + Default;

    /// Convert a domain value into its protobuf wire struct.
    ///
    /// # Errors
    /// Returns [`ConvertError::UnknownEnum`] if an open enum or union carries `Unknown`, or
    /// [`ConvertError::InvalidField`] if a date/key cannot be represented.
    fn to_proto(&self) -> Result<Self::Proto, ConvertError>;

    /// Validate and convert a decoded protobuf wire struct into the domain value.
    ///
    /// # Errors
    /// Returns [`ConvertError::Refused`] or [`ConvertError::InvalidField`] when any schema
    /// or domain invariant is violated.
    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError>;

    /// Encode this domain value directly to protobuf bytes.
    ///
    /// # Errors
    /// Same as [`Self::to_proto`].
    fn encode_proto(&self) -> Result<Vec<u8>, ConvertError> {
        Ok(self.to_proto()?.encode_to_vec())
    }

    /// Decode, validate, and convert protobuf bytes into this domain value.
    ///
    /// # Errors
    /// Returns [`ConvertError::Decode`] on malformed wire bytes, or any error from
    /// [`Self::from_proto`].
    fn decode_proto(bytes: &[u8]) -> Result<Self, ConvertError> {
        let wire = Self::Proto::decode(bytes).map_err(|_| ConvertError::Decode)?;
        Self::from_proto(wire)
    }
}

pub(crate) fn req<T>(value: Option<T>, field: &'static str) -> Result<T, ConvertError> {
    value.ok_or(ConvertError::InvalidField(field))
}

pub(crate) fn map_vec<T, U>(
    items: Vec<T>,
    f: impl FnMut(T) -> Result<U, ConvertError>,
) -> Result<Vec<U>, ConvertError> {
    items.into_iter().map(f).collect()
}

pub(crate) fn map_slice<T, U>(
    items: &[T],
    f: impl FnMut(&T) -> Result<U, ConvertError>,
) -> Result<Vec<U>, ConvertError> {
    items.iter().map(f).collect()
}

pub(crate) fn map_opt<T, U>(
    item: Option<T>,
    f: impl FnOnce(T) -> Result<U, ConvertError>,
) -> Result<Option<U>, ConvertError> {
    item.map(f).transpose()
}

pub(crate) fn map_opt_ref<T, U>(
    item: Option<&T>,
    f: impl FnOnce(&T) -> Result<U, ConvertError>,
) -> Result<Option<U>, ConvertError> {
    item.map(f).transpose()
}

mod account;
mod client;
mod command;
mod common;
mod core_msg;
mod driver;
mod error;
mod finder;
mod hello;
mod help;
mod kept;
mod notification;
mod play;
mod screen;
