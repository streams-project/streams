//! A page's `ttl_s`, read straight off the protobuf wire.
//!
//! The offline layer keeps any cacheable page and needs only how long it stays good. On JSON it
//! reads `ttl_s` by name and ignores the rest. Protobuf has no view by name, but it has one by
//! number: a reader that knows one field number takes that field and skips every other. The
//! numbers differ per message, so this table names them; `tests/ttl.rs` checks it against the
//! descriptor, both ways, so a page that gains a `ttl_s` cannot be missed here.

use prost::encoding::{DecodeContext, WireType, decode_key, decode_varint, skip_field};

/// Each page message that carries `ttl_s`, by its name in the route table
/// (`contract::api::Route::response`), with the field number of `ttl_s` in it.
pub const TTL_FIELDS: &[(&str, u32)] =
    &[("Hello", 11), ("Nav", 2), ("ProfileGate", 2), ("Screen", 3)];

/// The field number of `ttl_s` in the message a route answers with, if it has one.
#[must_use]
pub fn ttl_field(response: &str) -> Option<u32> {
    TTL_FIELDS
        .iter()
        .find(|(name, _)| *name == response)
        .map(|(_, number)| *number)
}

/// `ttl_s` of an encoded page. `None` when the message has no such field, the page does not
/// carry it, or the bytes are not protobuf.
#[must_use]
pub fn ttl_s(response: &str, bytes: &[u8]) -> Option<u32> {
    let number = ttl_field(response)?;
    let mut buf = bytes;
    let mut found = None;
    while !buf.is_empty() {
        let (tag, wire_type) = decode_key(&mut buf).ok()?;
        if tag == number && wire_type == WireType::Varint {
            // The last value of a scalar field wins, as in every protobuf reader.
            found = Some(u32::try_from(decode_varint(&mut buf).ok()?).ok()?);
        } else {
            skip_field(wire_type, tag, &mut buf, DecodeContext::default()).ok()?;
        }
    }
    found
}
