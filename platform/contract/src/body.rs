//! The bytes of an http body or a kept value.
//!
//! On the protobuf wire this is `bytes`. On the JSON wire it is a string, as it was before
//! decision 82, so a JSON host reads and writes exactly what it did: a JSON handle only ever puts
//! UTF-8 text in a body. Writing a body that is not UTF-8 to JSON fails instead of mangling it.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

/// Bytes that travel as a string on the JSON wire and as `bytes` on the protobuf wire.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct Body(pub Vec<u8>);

impl Body {
    /// The bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The bytes as text, when they are UTF-8.
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        core::str::from_utf8(&self.0).ok()
    }

    /// The bytes as owned text, when they are UTF-8. A JSON host's way out of a body.
    #[must_use]
    pub fn into_text(self) -> Option<String> {
        String::from_utf8(self.0).ok()
    }

    /// Number of bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// True when there are no bytes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<String> for Body {
    fn from(text: String) -> Self {
        Self(text.into_bytes())
    }
}

impl From<&str> for Body {
    fn from(text: &str) -> Self {
        Self(text.as_bytes().to_vec())
    }
}

impl From<Vec<u8>> for Body {
    fn from(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}

impl fmt::Debug for Body {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.as_text() {
            Some(text) => fmt::Debug::fmt(text, f),
            None => write!(f, "Body({} bytes)", self.0.len()),
        }
    }
}

impl serde::Serialize for Body {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.as_text() {
            Some(text) => serializer.serialize_str(text),
            None => Err(serde::ser::Error::custom(
                "a body that is not UTF-8 has no JSON form",
            )),
        }
    }
}

impl<'de> serde::Deserialize<'de> for Body {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::from)
    }
}

/// A plain string, inline, so the generated JSON client types keep `String` for every body.
#[cfg(feature = "schema")]
impl schemars::JsonSchema for Body {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> alloc::borrow::Cow<'static, str> {
        "String".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        String::json_schema(generator)
    }
}

#[cfg(test)]
mod tests {
    use super::Body;
    use alloc::vec;

    #[test]
    fn a_body_is_a_string_on_the_json_wire() {
        let body = Body::from("{\"a\":1}");
        let text = serde_json::to_string(&body).unwrap();
        assert_eq!(text, "\"{\\\"a\\\":1}\"");
        assert_eq!(serde_json::from_str::<Body>(&text).unwrap(), body);
    }

    #[test]
    fn a_body_that_is_not_utf8_has_no_json_form() {
        assert!(serde_json::to_string(&Body(vec![0xff, 0x00])).is_err());
    }
}
