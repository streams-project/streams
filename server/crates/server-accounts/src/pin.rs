//! Bounded `spawn_blocking` bcrypt execution and profile PIN hashing/verification.
//!
//! All `bcrypt::hash` and `bcrypt::verify` calls run off the async Tokio runtime via
//! `tokio::task::spawn_blocking` gated by a bounded [`BcryptLimiter`] semaphore so
//! credential-stuffing spikes fail fast with [`BcryptError::TooBusy`] instead of stalling
//! Tokio I/O workers.

use std::sync::{Arc, OnceLock};

use server_domain::pin::{PinCheck, PinRow};
use server_domain::store::{StoreError, StoreResult};
use thiserror::Error;
use tokio::sync::Semaphore;

/// The cost for new PIN hashes.
pub const PIN_COST: u32 = 10;

/// Default maximum concurrent bcrypt operations across an auth/PIN limiter.
pub const DEFAULT_BCRYPT_PERMITS: usize = 4;

/// Failure returned when bounded bcrypt execution rejects or fails.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum BcryptError {
    #[error("bcrypt concurrency limit reached")]
    TooBusy,
    #[error("bcrypt task failed")]
    Failed,
}

/// Semaphore-bounded `spawn_blocking` executor for bcrypt hashing and verification.
#[derive(Clone, Debug)]
pub struct BcryptLimiter {
    semaphore: Arc<Semaphore>,
    max_permits: usize,
}

impl Default for BcryptLimiter {
    fn default() -> Self {
        Self::new(DEFAULT_BCRYPT_PERMITS)
    }
}

impl BcryptLimiter {
    /// Create a limiter permitting at most `max_permits` concurrent bcrypt operations (min 1).
    #[must_use]
    pub fn new(max_permits: usize) -> Self {
        let clamped = max_permits.clamp(1, Semaphore::MAX_PERMITS);
        Self {
            semaphore: Arc::new(Semaphore::new(clamped)),
            max_permits: clamped,
        }
    }

    /// Configured maximum concurrent bcrypt permits.
    #[must_use]
    pub const fn max_permits(&self) -> usize {
        self.max_permits
    }

    /// Currently available permits (primarily for diagnostics and tests).
    #[must_use]
    pub fn available_permits(&self) -> usize {
        self.semaphore.available_permits()
    }

    /// Hash `secret` with bcrypt `cost` on a blocking thread, returning [`BcryptError::TooBusy`]
    /// immediately if all permits are saturated.
    ///
    /// # Errors
    /// Returns [`BcryptError::TooBusy`] on saturation or [`BcryptError::Failed`] on task/hash error.
    pub async fn hash(&self, secret: &str, cost: u32) -> Result<String, BcryptError> {
        let permit = self
            .semaphore
            .clone()
            .try_acquire_owned()
            .map_err(|_| BcryptError::TooBusy)?;
        let owned = secret.to_owned();
        let res = tokio::task::spawn_blocking(move || {
            let _hold = permit;
            bcrypt::hash(owned, cost)
        })
        .await
        .map_err(|_| BcryptError::Failed)?;
        res.map_err(|_| BcryptError::Failed)
    }

    /// Verify `secret` against `hash` on a blocking thread, returning [`BcryptError::TooBusy`]
    /// immediately if all permits are saturated.
    ///
    /// # Errors
    /// Returns [`BcryptError::TooBusy`] on saturation or [`BcryptError::Failed`] on task failure or malformed stored hash.
    pub async fn verify(&self, secret: &str, hash: &str) -> Result<bool, BcryptError> {
        let permit = self
            .semaphore
            .clone()
            .try_acquire_owned()
            .map_err(|_| BcryptError::TooBusy)?;
        let secret = secret.to_owned();
        let hash = hash.to_owned();
        tokio::task::spawn_blocking(move || {
            let _hold = permit;
            bcrypt::verify(secret, &hash)
        })
        .await
        .map_err(|_| BcryptError::Failed)?
        .map_err(|_| BcryptError::Failed)
    }
}

static SHARED_BCRYPT: OnceLock<BcryptLimiter> = OnceLock::new();

/// Set the shared budget before creating the authentication service.
///
/// # Errors
/// Returns the requested limiter if another caller already initialized the budget.
pub fn configure_bcrypt(permits: usize) -> Result<(), BcryptLimiter> {
    SHARED_BCRYPT.set(BcryptLimiter::new(permits.clamp(1, 64)))
}

/// Process-wide password and PIN budget. Library users get the default unless configured.
#[must_use]
pub fn shared_bcrypt_limiter() -> &'static BcryptLimiter {
    SHARED_BCRYPT.get_or_init(BcryptLimiter::default)
}

/// Hash a profile PIN via bounded `spawn_blocking`.
///
/// # Errors
/// Returns [`BcryptError::TooBusy`] on saturation or [`BcryptError::Failed`] on hash failure.
pub async fn hash_pin_async(limiter: &BcryptLimiter, pin: &str) -> Result<String, BcryptError> {
    limiter.hash(pin, PIN_COST).await
}

/// Skip bcrypt when the domain rule will return Locked or Missing.
pub(crate) async fn verify_attempt(row: &PinRow, check: PinCheck<'_>) -> StoreResult<bool> {
    let Some(pin) = check.pin else {
        return Ok(false);
    };
    if row
        .locked_until_ms
        .is_some_and(|until| until > check.now_ms)
    {
        return Ok(false);
    }
    shared_bcrypt_limiter()
        .verify(pin, &row.hash)
        .await
        .map_err(|_| StoreError::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn pin_hash_verifies_the_matching_pin_and_rejects_others() {
        let limiter = BcryptLimiter::new(2);
        let hash = limiter.hash("1234", 4).await.expect("bcrypt test hash");
        assert!(limiter.verify("1234", &hash).await.unwrap());
        assert!(!limiter.verify("0000", &hash).await.unwrap());
        assert_eq!(
            limiter.verify("1234", "invalid").await,
            Err(BcryptError::Failed)
        );
    }

    #[tokio::test]
    async fn bcrypt_limiter_rejects_with_too_busy_when_saturated() {
        let limiter = BcryptLimiter::new(1);
        let held = limiter.semaphore.clone().try_acquire_owned().unwrap();
        assert_eq!(
            limiter
                .verify("1234", "$2b$04$abcdefghijklmnopqrstuv")
                .await,
            Err(BcryptError::TooBusy)
        );
        assert_eq!(limiter.hash("1234", 4).await, Err(BcryptError::TooBusy));
        drop(held);
        assert_eq!(limiter.available_permits(), 1);
    }
}
