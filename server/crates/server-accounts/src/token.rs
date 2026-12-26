//! Random opaque token and ID generation. Hashing, derivation, and ID value types live in
//! `server-domain`.

use rand::RngCore;
use server_domain::{AccountId, ProfileId, SessionId};
use uuid::Uuid;

/// A new random account id.
#[must_use]
pub fn new_account_id() -> AccountId {
    AccountId::from_uuid(Uuid::new_v4())
}

/// A new random profile id.
#[must_use]
pub fn new_profile_id() -> ProfileId {
    ProfileId::from_uuid(Uuid::new_v4())
}

/// A new random device session id.
#[must_use]
pub fn new_session_id() -> SessionId {
    SessionId::from_uuid(Uuid::new_v4())
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}

/// A new token of 256 random bits.
#[must_use]
pub fn new_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    hex(&bytes)
}

#[cfg(test)]
mod tests {
    use server_domain::hash_token;

    use super::*;

    #[test]
    fn tokens_differ_and_hashes_are_stable() {
        let (a, b) = (new_token(), new_token());
        assert_ne!(a, b);
        assert_eq!(a.len(), 64);
        assert_eq!(hash_token(&a), hash_token(&a));
        assert_ne!(hash_token(&a), hash_token(&b));
    }
}
