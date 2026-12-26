//! The secrets port, on local storage.
//!
//! Local storage holds text, and a protobuf handle keeps its session as bytes (decision 82). A
//! value written here carries [`MARK`] and its bytes in hex. A value with no mark was written by a
//! build that kept text (the JSON session, the hex device key) and reads back as its UTF-8 bytes,
//! so the move to protobuf does not sign anyone out. Kept JSON starts with `{` and a device key is
//! bare hex, so neither starts with the mark.

use contract::Body;
use contract::core_msg::{EventBody, SecretOp};

use crate::host::window;

/// The mark of a value written as hex by this build.
pub const MARK: &str = "hex:";

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

/// Bytes as the text local storage keeps.
#[must_use]
pub fn to_text(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(MARK.len() + bytes.len() * 2);
    text.push_str(MARK);
    for byte in bytes {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

/// What local storage kept, as bytes. `None` for a marked value that is not hex.
#[must_use]
pub fn from_text(held: &str) -> Option<Vec<u8>> {
    let Some(hex) = held.strip_prefix(MARK) else {
        return Some(held.as_bytes().to_vec());
    };
    if hex.len() % 2 != 0 {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok())
        .collect()
}

pub fn perform(op: SecretOp, name: &str, value: Option<Body>) -> EventBody {
    let key = format!("secret:{name}");
    let Some(store) = storage() else {
        return EventBody::Unsupported;
    };
    let mut held = None;
    match op {
        SecretOp::Get => {
            held = store
                .get_item(&key)
                .ok()
                .flatten()
                .and_then(|text| from_text(&text));
        }
        SecretOp::Put => {
            // A refused write is not a write: a full or blocked store would otherwise sign the
            // viewer out at the next load, where the core keeps the tokens in memory instead.
            let text = to_text(value.unwrap_or_default().as_bytes());
            if store.set_item(&key, &text).is_err() {
                return EventBody::Unsupported;
            }
        }
        _ => {
            let _ = store.remove_item(&key);
        }
    }
    EventBody::SecretDone {
        value: held.map(Body),
    }
}

#[cfg(test)]
mod tests {
    use super::{MARK, from_text, to_text};

    #[test]
    fn bytes_that_are_no_text_read_back_whole() {
        let bytes = [0x0a, 0x02, b'r', b't', 0xff, 0x00];
        assert_eq!(from_text(&to_text(&bytes)).as_deref(), Some(&bytes[..]));
        assert!(to_text(&bytes).starts_with(MARK));
    }

    #[test]
    fn a_value_an_earlier_build_kept_as_text_reads_as_its_bytes() {
        let session = r#"{"refresh_token":"rt","user_id":"u1","email":"a@b.example"}"#;
        assert_eq!(from_text(session).as_deref(), Some(session.as_bytes()));
        let key = "00112233445566778899aabbccddeeff";
        assert_eq!(from_text(key).as_deref(), Some(key.as_bytes()));
    }

    #[test]
    fn a_marked_value_that_is_not_hex_is_nothing() {
        assert_eq!(from_text("hex:zz"), None);
        assert_eq!(from_text("hex:abc"), None);
    }
}
