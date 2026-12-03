//! Bcrypt hashing and verification for profile PINs. The state machine lives in `server-domain`.

/// The cost for new hashes.
pub const PIN_COST: u32 = 10;

/// A hash for a new PIN.
///
/// # Panics
/// Never for a PIN of four digits and a fixed cost.
#[must_use]
pub fn hash_pin(pin: &str) -> String {
    bcrypt::hash(pin, PIN_COST).expect("bcrypt hashes short text at a valid cost")
}

/// Verify a PIN against a stored bcrypt hash.
#[must_use]
pub fn verify_pin(pin: &str, hash: &str) -> bool {
    bcrypt::verify(pin, hash).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_hash_verifies_the_matching_pin_and_rejects_others() {
        let hash = bcrypt::hash("1234", 4).expect("bcrypt test hash");
        assert!(verify_pin("1234", &hash));
        assert!(!verify_pin("0000", &hash));
    }
}
