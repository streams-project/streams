//! Hybrid short-lived signed access tokens and `ArcSwap`-backed edge revocation state.
//!
//! # Revocation & Multi-Instance Consistency Model
//!
//! 1. **Immediate local invalidation:** Logout, refresh-token reuse detection, password/email
//!    changes, or profile/PIN limit changes immediately call [`RevocationCache::revoke_session`],
//!    [`RevocationCache::bump_account_epoch`], or [`RevocationCache::bump_global_epoch`], atomically
//!    swapping the local [`RevocationState`] snapshot for zero-latency rejection on this instance.
//! 2. **Multi-instance consistency & fail-closed staleness:** Every signed token carries a monotonic
//!    `permission_epoch` and `session_id`. Instances synchronize their local [`RevocationState`]
//!    from PostgreSQL via [`RevocationCache::refresh_from_store`] (driven by a periodic polling
//!    interval and/or `LISTEN revocation_events` wakeups via [`RevocationCache::on_notify_signal`]).
//!    If `now_ms - state.refreshed_at_ms > max_staleness_ms` (e.g. during a DB notification outage),
//!    [`RevocationCache::check_access`] **fails closed** by returning [`AccessDecision::VerifyWithDb`]
//!    rather than trusting a stale cache.
//! 3. **Cold-start / process-restart bootstrap:** A newly started [`RevocationCache::new_unprimed`]
//!    begins with `refreshed_at_ms = 0`, so every request routes to [`AccessDecision::VerifyWithDb`]
//!    until [`RevocationCache::bootstrap_from_store`] loads active session revocations and
//!    account/global permission epochs from the database.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use arc_swap::ArcSwap;
use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use server_domain::{AccountId, ProfileId, SessionId};
use sha2::Sha256;
use thiserror::Error;

type HmacSha256 = Hmac<Sha256>;

/// Default short-lived access token TTL: 5 minutes (300,000 ms).
pub const DEFAULT_ACCESS_TTL_MS: u64 = 5 * 60 * 1000;

/// Default maximum staleness window before failing closed to DB verification (30 seconds).
pub const DEFAULT_MAX_STALENESS_MS: u64 = 30 * 1000;

/// Maximum forward clock skew tolerated on `issued_at_ms` (30 seconds).
pub const MAX_CLOCK_SKEW_MS: u64 = 30 * 1000;

const TOKEN_PREFIX: &str = "ht1.";

/// Claims embedded in a short-lived signed hybrid access token.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HybridClaims {
    pub session_id: SessionId,
    pub account_id: AccountId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<ProfileId>,
    pub permission_epoch: u64,
    pub issued_at_ms: u64,
    pub expires_at_ms: u64,
    pub key_id: String,
}

impl HybridClaims {
    /// Construct claims using [`DEFAULT_ACCESS_TTL_MS`] from `issued_at_ms`.
    #[must_use]
    pub fn new(
        session_id: SessionId,
        account_id: AccountId,
        profile_id: Option<ProfileId>,
        permission_epoch: u64,
        issued_at_ms: u64,
        key_id: impl Into<String>,
    ) -> Self {
        Self {
            session_id,
            account_id,
            profile_id,
            permission_epoch,
            issued_at_ms,
            expires_at_ms: issued_at_ms.saturating_add(DEFAULT_ACCESS_TTL_MS),
            key_id: key_id.into(),
        }
    }
}

/// Errors returned during token signing or verification.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum HybridTokenError {
    #[error("malformed hybrid token")]
    Malformed,
    #[error("unknown or retired signing key")]
    UnknownKey,
    #[error("invalid token signature")]
    BadSignature,
    #[error("hybrid token expired")]
    Expired,
    #[error("hybrid token issued in the future")]
    NotYetValid,
    #[error("session or permission epoch revoked")]
    Revoked,
    #[error("signing key ring has no active key")]
    MissingActiveKey,
}

/// Rotating HMAC-SHA256 signing key ring. Secret bytes are hidden from `Debug` output.
#[derive(Clone)]
pub struct KeyRing {
    active_key_id: String,
    keys: HashMap<String, [u8; 32]>,
}

impl std::fmt::Debug for KeyRing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyRing")
            .field("active_key_id", &self.active_key_id)
            .field("key_count", &self.keys.len())
            .finish()
    }
}

impl KeyRing {
    /// Create a key ring with one active 256-bit HMAC-SHA256 key.
    #[must_use]
    pub fn new(active_key_id: impl Into<String>, secret: [u8; 32]) -> Self {
        let id = active_key_id.into();
        let mut keys = HashMap::new();
        keys.insert(id.clone(), secret);
        Self {
            active_key_id: id,
            keys,
        }
    }

    /// Add a verification key (e.g. previous key during rotation) or rotate to a new active key.
    pub fn add_key(&mut self, key_id: impl Into<String>, secret: [u8; 32], make_active: bool) {
        let id = key_id.into();
        self.keys.insert(id.clone(), secret);
        if make_active {
            self.active_key_id = id;
        }
    }

    /// Retire an old key so tokens signed under it are no longer accepted.
    pub fn retire_key(&mut self, key_id: &str) -> bool {
        if key_id == self.active_key_id {
            return false;
        }
        self.keys.remove(key_id).is_some()
    }

    /// Active key identifier used for newly signed tokens.
    #[must_use]
    pub fn active_key_id(&self) -> &str {
        &self.active_key_id
    }

    /// Sign `claims` with the active key, returning a compact `ht1.<payload>.<mac>` token.
    ///
    /// # Errors
    /// Returns [`HybridTokenError::MissingActiveKey`] if `active_key_id` is absent.
    pub fn sign(&self, claims: &HybridClaims) -> Result<String, HybridTokenError> {
        let secret = self
            .keys
            .get(&self.active_key_id)
            .ok_or(HybridTokenError::MissingActiveKey)?;

        let mut stamped = claims.clone();
        if stamped.key_id != self.active_key_id {
            stamped.key_id = self.active_key_id.clone();
        }
        let json = serde_json::to_vec(&stamped).map_err(|_| HybridTokenError::Malformed)?;
        let payload_b64 = URL_SAFE_NO_PAD.encode(json);

        let mut mac =
            HmacSha256::new_from_slice(secret).map_err(|_| HybridTokenError::MissingActiveKey)?;
        mac.update(TOKEN_PREFIX.as_bytes());
        mac.update(payload_b64.as_bytes());
        let sig = mac.finalize().into_bytes();
        let sig_b64 = URL_SAFE_NO_PAD.encode(sig);

        Ok(format!("{TOKEN_PREFIX}{payload_b64}.{sig_b64}"))
    }

    /// Verify signature and time bounds of `token` at `now_ms` without consulting revocation state.
    ///
    /// # Errors
    /// Returns [`HybridTokenError`] on malformed syntax, unknown key, bad MAC, or expiry.
    pub fn verify(&self, token: &str, now_ms: u64) -> Result<HybridClaims, HybridTokenError> {
        let rest = token
            .strip_prefix(TOKEN_PREFIX)
            .ok_or(HybridTokenError::Malformed)?;
        let (payload_b64, sig_b64) = rest.split_once('.').ok_or(HybridTokenError::Malformed)?;
        if payload_b64.is_empty() || sig_b64.is_empty() || sig_b64.contains('.') {
            return Err(HybridTokenError::Malformed);
        }

        let payload_bytes = URL_SAFE_NO_PAD
            .decode(payload_b64)
            .map_err(|_| HybridTokenError::Malformed)?;
        let sig_bytes = URL_SAFE_NO_PAD
            .decode(sig_b64)
            .map_err(|_| HybridTokenError::Malformed)?;

        let claims: HybridClaims =
            serde_json::from_slice(&payload_bytes).map_err(|_| HybridTokenError::Malformed)?;

        let secret = self
            .keys
            .get(&claims.key_id)
            .ok_or(HybridTokenError::UnknownKey)?;
        let mut mac =
            HmacSha256::new_from_slice(secret).map_err(|_| HybridTokenError::UnknownKey)?;
        mac.update(TOKEN_PREFIX.as_bytes());
        mac.update(payload_b64.as_bytes());
        mac.verify_slice(&sig_bytes)
            .map_err(|_| HybridTokenError::BadSignature)?;

        if claims.expires_at_ms <= claims.issued_at_ms {
            return Err(HybridTokenError::Malformed);
        }
        if claims.issued_at_ms > now_ms.saturating_add(MAX_CLOCK_SKEW_MS) {
            return Err(HybridTokenError::NotYetValid);
        }
        if now_ms >= claims.expires_at_ms {
            return Err(HybridTokenError::Expired);
        }
        Ok(claims)
    }
}

/// Immutable revocation snapshot held inside `ArcSwap`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RevocationState {
    pub revoked_sessions: HashSet<SessionId>,
    pub account_min_epoch: HashMap<AccountId, u64>,
    pub global_epoch: u64,
    pub refreshed_at_ms: u64,
}

/// Decision returned when checking verified claims against [`RevocationCache`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessDecision {
    /// Verified locally against fresh revocation state.
    Verified(HybridClaims),
    /// Cache is unprimed or older than `max_staleness_ms`; caller must fail closed to DB lookup.
    VerifyWithDb(HybridClaims),
}

/// Backing database source used to bootstrap or refresh [`RevocationCache`] across instances.
#[async_trait]
pub trait RevocationSyncSource: Send + Sync {
    async fn fetch_revocation_state(&self, now_ms: u64) -> Result<RevocationState, String>;
}

/// Lock-free read path (`ArcSwap`) for hybrid token revocation checks.
pub struct RevocationCache {
    state: ArcSwap<RevocationState>,
    max_staleness_ms: u64,
    write_lock: Mutex<()>,
}

impl std::fmt::Debug for RevocationCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let snap = self.state.load();
        f.debug_struct("RevocationCache")
            .field("max_staleness_ms", &self.max_staleness_ms)
            .field("revoked_sessions", &snap.revoked_sessions.len())
            .field("account_epochs", &snap.account_min_epoch.len())
            .field("global_epoch", &snap.global_epoch)
            .field("refreshed_at_ms", &snap.refreshed_at_ms)
            .finish()
    }
}

impl RevocationCache {
    /// Construct an unprimed cache (`refreshed_at_ms = 0`) for cold start.
    /// Fails closed ([`AccessDecision::VerifyWithDb`]) until bootstrapped from DB.
    #[must_use]
    pub fn new_unprimed(max_staleness_ms: u64) -> Self {
        Self {
            state: ArcSwap::from_pointee(RevocationState::default()),
            max_staleness_ms,
            write_lock: Mutex::new(()),
        }
    }

    /// Construct a primed cache from an initial snapshot.
    #[must_use]
    pub fn with_initial_state(initial: RevocationState, max_staleness_ms: u64) -> Self {
        Self {
            state: ArcSwap::from_pointee(initial),
            max_staleness_ms,
            write_lock: Mutex::new(()),
        }
    }

    /// Read the current snapshot lock-free.
    #[must_use]
    pub fn snapshot(&self) -> Arc<RevocationState> {
        self.state.load_full()
    }

    fn update_state(&self, mutator: impl FnOnce(&mut RevocationState)) {
        let _guard = self
            .write_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut next = (*self.state.load_full()).clone();
        mutator(&mut next);
        self.state.store(Arc::new(next));
    }

    /// Immediately revoke a single session locally (logout, reuse detection, admin revoke).
    pub fn revoke_session(&self, session_id: SessionId, now_ms: u64) {
        self.update_state(|s| {
            s.revoked_sessions.insert(session_id);
            s.refreshed_at_ms = s.refreshed_at_ms.max(now_ms);
        });
    }

    /// Immediately bump an account's monotonic minimum `permission_epoch` locally.
    pub fn bump_account_epoch(&self, account_id: AccountId, new_min_epoch: u64, now_ms: u64) {
        self.update_state(|s| {
            let entry = s.account_min_epoch.entry(account_id).or_insert(0);
            *entry = (*entry).max(new_min_epoch);
            s.refreshed_at_ms = s.refreshed_at_ms.max(now_ms);
        });
    }

    /// Immediately bump the global minimum `permission_epoch` locally (e.g. emergency invalidation).
    pub fn bump_global_epoch(&self, new_global_epoch: u64, now_ms: u64) {
        self.update_state(|s| {
            s.global_epoch = s.global_epoch.max(new_global_epoch);
            s.refreshed_at_ms = s.refreshed_at_ms.max(now_ms);
        });
    }

    /// Replace/merge state from an authoritative DB snapshot (cold-start bootstrap or periodic sync).
    /// Monotonic epochs never regress across concurrent local invalidations.
    pub fn apply_db_sync(&self, incoming: RevocationState) {
        self.update_state(|s| {
            for sid in incoming.revoked_sessions {
                s.revoked_sessions.insert(sid);
            }
            for (acct, epoch) in incoming.account_min_epoch {
                let entry = s.account_min_epoch.entry(acct).or_insert(0);
                *entry = (*entry).max(epoch);
            }
            s.global_epoch = s.global_epoch.max(incoming.global_epoch);
            s.refreshed_at_ms = s.refreshed_at_ms.max(incoming.refreshed_at_ms);
        });
    }

    /// Cold-start / process-restart bootstrap from the authoritative DB store.
    ///
    /// # Errors
    /// Propagates store read errors; cache remains unprimed (fail-closed) on failure.
    pub async fn bootstrap_from_store(
        &self,
        source: &dyn RevocationSyncSource,
        now_ms: u64,
    ) -> Result<(), String> {
        self.refresh_from_store(source, now_ms).await
    }

    /// Refresh revocation state from the authoritative DB store (periodic poll or `LISTEN/NOTIFY`).
    ///
    /// # Errors
    /// Propagates store read errors without advancing `refreshed_at_ms`.
    pub async fn refresh_from_store(
        &self,
        source: &dyn RevocationSyncSource,
        now_ms: u64,
    ) -> Result<(), String> {
        let mut snap = source.fetch_revocation_state(now_ms).await?;
        snap.refreshed_at_ms = snap.refreshed_at_ms.max(now_ms);
        self.apply_db_sync(snap);
        Ok(())
    }

    /// Hook invoked when PostgreSQL `LISTEN revocation_events` delivers an invalidation payload.
    /// Applies immediate local invalidation for session/account events, or triggers a DB refresh.
    ///
    /// # Errors
    /// Propagates store errors when a full refresh is required.
    pub async fn on_notify_signal(
        &self,
        signal: RevocationSignal,
        source: &dyn RevocationSyncSource,
        now_ms: u64,
    ) -> Result<(), String> {
        match signal {
            RevocationSignal::SessionRevoked(sid) => {
                self.revoke_session(sid, now_ms);
                Ok(())
            }
            RevocationSignal::AccountEpochBumped {
                account_id,
                min_epoch,
            } => {
                self.bump_account_epoch(account_id, min_epoch, now_ms);
                Ok(())
            }
            RevocationSignal::GlobalEpochBumped { global_epoch } => {
                self.bump_global_epoch(global_epoch, now_ms);
                Ok(())
            }
            RevocationSignal::FullResync => self.refresh_from_store(source, now_ms).await,
        }
    }

    /// Verify `token` cryptographically and check the `ArcSwap` revocation snapshot.
    ///
    /// # Errors
    /// Returns [`HybridTokenError::Revoked`] when the session or epoch is revoked, or any signature/expiry error.
    pub fn verify_and_check(
        &self,
        ring: &KeyRing,
        token: &str,
        now_ms: u64,
    ) -> Result<AccessDecision, HybridTokenError> {
        let claims = ring.verify(token, now_ms)?;
        self.check_claims(claims, now_ms)
    }

    /// Check already-verified `claims` against the `ArcSwap` revocation snapshot.
    ///
    /// # Errors
    /// Returns [`HybridTokenError::Revoked`] when revoked.
    pub fn check_claims(
        &self,
        claims: HybridClaims,
        now_ms: u64,
    ) -> Result<AccessDecision, HybridTokenError> {
        let snap = self.state.load();
        if snap.revoked_sessions.contains(&claims.session_id) {
            return Err(HybridTokenError::Revoked);
        }
        if claims.permission_epoch < snap.global_epoch {
            return Err(HybridTokenError::Revoked);
        }
        if snap
            .account_min_epoch
            .get(&claims.account_id)
            .is_some_and(|&min| claims.permission_epoch < min)
        {
            return Err(HybridTokenError::Revoked);
        }
        if snap.refreshed_at_ms == 0
            || now_ms.saturating_sub(snap.refreshed_at_ms) > self.max_staleness_ms
        {
            return Ok(AccessDecision::VerifyWithDb(claims));
        }
        Ok(AccessDecision::Verified(claims))
    }
}

/// Cross-instance invalidation notification payload (e.g. from Postgres `LISTEN/NOTIFY`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RevocationSignal {
    SessionRevoked(SessionId),
    AccountEpochBumped {
        account_id: AccountId,
        min_epoch: u64,
    },
    GlobalEpochBumped {
        global_epoch: u64,
    },
    FullResync,
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    struct MockSyncSource {
        state: Mutex<RevocationState>,
    }

    #[async_trait]
    impl RevocationSyncSource for MockSyncSource {
        async fn fetch_revocation_state(&self, now_ms: u64) -> Result<RevocationState, String> {
            let mut s = self.state.lock().unwrap().clone();
            s.refreshed_at_ms = now_ms;
            Ok(s)
        }
    }

    fn test_ring() -> KeyRing {
        KeyRing::new("k1", [0x42; 32])
    }

    #[test]
    fn sign_verify_and_key_rotation_work_and_tamper_fails() {
        let mut ring = test_ring();
        let now = 1_700_000_000_000_u64;
        let claims = HybridClaims::new(
            SessionId::new(),
            AccountId::new(),
            Some(ProfileId::new()),
            3,
            now,
            "ignored",
        );

        let tok_k1 = ring.sign(&claims).unwrap();
        let decoded = ring.verify(&tok_k1, now + 1_000).unwrap();
        assert_eq!(decoded.key_id, "k1");
        assert_eq!(decoded.session_id, claims.session_id);
        assert_eq!(decoded.permission_epoch, 3);

        // Rotate to k2 while keeping k1 in verification set.
        ring.add_key("k2", [0x99; 32], true);
        let tok_k2 = ring.sign(&claims).unwrap();
        assert_eq!(ring.verify(&tok_k2, now + 1_000).unwrap().key_id, "k2");
        assert_eq!(ring.verify(&tok_k1, now + 1_000).unwrap().key_id, "k1");

        // Retiring k1 invalidates k1 tokens while k2 stays valid.
        assert!(ring.retire_key("k1"));
        assert_eq!(ring.verify(&tok_k1, now + 1_000), Err(HybridTokenError::UnknownKey));
        assert!(ring.verify(&tok_k2, now + 1_000).is_ok());

        // Tampering fails MAC check.
        let mut tampered = tok_k2.clone();
        let last = tampered.pop().unwrap();
        tampered.push(if last == 'A' { 'B' } else { 'A' });
        assert_eq!(
            ring.verify(&tampered, now + 1_000),
            Err(HybridTokenError::BadSignature)
        );

        // Expiry enforced strictly.
        assert_eq!(
            ring.verify(&tok_k2, claims.expires_at_ms),
            Err(HybridTokenError::Expired)
        );
    }

    #[tokio::test]
    async fn revocation_cache_handles_cold_start_staleness_and_immediate_invalidation() {
        let ring = test_ring();
        let sid = SessionId::new();
        let aid = AccountId::new();
        let now = 1_700_000_000_000_u64;
        let claims = HybridClaims::new(sid, aid, None, 2, now, "k1");
        let token = ring.sign(&claims).unwrap();

        // 1. Cold start fails closed to VerifyWithDb until bootstrapped.
        let cache = RevocationCache::new_unprimed(30_000);
        assert!(matches!(
            cache.verify_and_check(&ring, &token, now + 100),
            Ok(AccessDecision::VerifyWithDb(_))
        ));

        // 2. Bootstrap from DB sync primes the cache.
        let source = MockSyncSource {
            state: Mutex::new(RevocationState::default()),
        };
        cache.bootstrap_from_store(&source, now + 100).await.unwrap();
        assert!(matches!(
            cache.verify_and_check(&ring, &token, now + 5_000),
            Ok(AccessDecision::Verified(_))
        ));

        // 3. Past max_staleness_ms fails closed to VerifyWithDb.
        assert!(matches!(
            cache.verify_and_check(&ring, &token, now + 35_000),
            Ok(AccessDecision::VerifyWithDb(_))
        ));

        // 4. Account epoch bump (or LISTEN/NOTIFY signal) immediately revokes older epochs.
        cache
            .on_notify_signal(
                RevocationSignal::AccountEpochBumped {
                    account_id: aid,
                    min_epoch: 3,
                },
                &source,
                now + 35_100,
            )
            .await
            .unwrap();
        assert_eq!(
            cache.verify_and_check(&ring, &token, now + 35_200),
            Err(HybridTokenError::Revoked)
        );

        // 5. Session revocation rejects even higher-epoch tokens for that session.
        let newer_claims = HybridClaims::new(sid, aid, None, 4, now + 35_000, "k1");
        let newer_token = ring.sign(&newer_claims).unwrap();
        assert!(matches!(
            cache.verify_and_check(&ring, &newer_token, now + 35_200),
            Ok(AccessDecision::Verified(_))
        ));
        cache.revoke_session(sid, now + 35_300);
        assert_eq!(
            cache.verify_and_check(&ring, &newer_token, now + 35_350),
            Err(HybridTokenError::Revoked)
        );
    }

    #[tokio::test]
    async fn microbenchmark_in_memory_vs_simulated_db_roundtrip() {
        let ring = test_ring();
        let now = 1_700_000_000_000_u64;
        let claims = HybridClaims::new(SessionId::new(), AccountId::new(), None, 1, now, "k1");
        let token = ring.sign(&claims).unwrap();
        let cache = RevocationCache::with_initial_state(
            RevocationState {
                refreshed_at_ms: now,
                ..RevocationState::default()
            },
            DEFAULT_MAX_STALENESS_MS,
        );

        // Measured in-memory HMAC-SHA256 + ArcSwap verification (real CPU timing).
        let iterations: u32 = 2_000;
        let start_mem = Instant::now();
        for _ in 0..iterations {
            let res = cache.verify_and_check(&ring, &token, now + 1_000).unwrap();
            assert!(matches!(res, AccessDecision::Verified(_)));
        }
        let mem_elapsed = start_mem.elapsed();
        let mem_per_op_ns = mem_elapsed.as_nanos() / u128::from(iterations);

        // Simulated DB round-trip baseline (explicitly synthetic 500 us sleep per lookup for 20 ops).
        let sim_ops: u32 = 20;
        let start_sim = Instant::now();
        for _ in 0..sim_ops {
            tokio::time::sleep(Duration::from_micros(500)).await;
        }
        let sim_per_op_ns = start_sim.elapsed().as_nanos() / u128::from(sim_ops);
        println!("measured_in_memory_ns_per_op={mem_per_op_ns} simulated_db_ns_per_op={sim_per_op_ns}");

        assert!(
            mem_per_op_ns < sim_per_op_ns,
            "measured in-memory ({mem_per_op_ns}ns/op) expected faster than simulated DB ({sim_per_op_ns}ns/op)"
        );
    }
}
