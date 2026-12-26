//! WebAuthn / Passkeys repository models and stores backed by `auth.webauthn_credentials`
//! and `auth.webauthn_challenges` (`0002_webauthn.sql`).

use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use server_domain::AccountId;
use sqlx::Row;
use sqlx::postgres::{PgPool, PgRow};
use thiserror::Error;
use time::OffsetDateTime;
use uuid::Uuid;

/// Allowed purposes for a single-use WebAuthn challenge (`auth.webauthn_challenges.purpose`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebAuthnPurpose {
    Registration,
    Authentication,
    StepUp,
}

impl WebAuthnPurpose {
    /// Wire/SQL word stored in `auth.webauthn_challenges.purpose`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Registration => "registration",
            Self::Authentication => "authentication",
            Self::StepUp => "step_up",
        }
    }

    /// Parse a SQL `purpose` text column into [`WebAuthnPurpose`].
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "registration" => Some(Self::Registration),
            "authentication" => Some(Self::Authentication),
            "step_up" => Some(Self::StepUp),
            _ => None,
        }
    }
}

/// Stored WebAuthn credential row (`auth.webauthn_credentials`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebAuthnCredential {
    pub id: Uuid,
    pub user_id: AccountId,
    pub credential_id: Vec<u8>,
    pub public_key_cose: Vec<u8>,
    pub sign_count: u32,
    pub transports: Vec<String>,
    pub aaguid: Option<Uuid>,
    pub backup_eligible: bool,
    pub backup_state: bool,
    pub label: String,
    pub created_at_ms: u64,
    pub last_used_at_ms: Option<u64>,
}

/// Input to persist a newly attested passkey/WebAuthn credential.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewWebAuthnCredential {
    pub user_id: AccountId,
    pub credential_id: Vec<u8>,
    pub public_key_cose: Vec<u8>,
    pub sign_count: u32,
    pub transports: Vec<String>,
    pub aaguid: Option<Uuid>,
    pub backup_eligible: bool,
    pub backup_state: bool,
    pub label: String,
    pub created_at_ms: u64,
}

/// Stored single-use WebAuthn challenge (`auth.webauthn_challenges`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebAuthnChallenge {
    pub id: Uuid,
    pub user_id: Option<AccountId>,
    pub purpose: WebAuthnPurpose,
    pub challenge: Vec<u8>,
    pub rp_id: String,
    pub expires_at_ms: u64,
    pub consumed_at_ms: Option<u64>,
    pub created_at_ms: u64,
}

/// Input to issue a single-use WebAuthn challenge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewWebAuthnChallenge {
    pub user_id: Option<AccountId>,
    pub purpose: WebAuthnPurpose,
    pub challenge: Vec<u8>,
    pub rp_id: String,
    pub expires_at_ms: u64,
    pub created_at_ms: u64,
}

/// Errors returned by WebAuthn credential/challenge persistence operations.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum WebAuthnError {
    #[error("credential or challenge not found")]
    NotFound,
    #[error("duplicate credential or challenge")]
    Duplicate,
    #[error("challenge expired or already consumed")]
    ChallengeInvalid,
    #[error("sign counter regression detected")]
    SignCountRegression,
    #[error("invalid credential or challenge input")]
    InvalidInput,
    #[error("webauthn store unavailable")]
    Unavailable,
}

/// Repository contract for WebAuthn credentials and single-use challenges.
#[async_trait]
pub trait WebAuthnStore: Send + Sync {
    async fn insert_credential(
        &self,
        input: &NewWebAuthnCredential,
    ) -> Result<WebAuthnCredential, WebAuthnError>;

    async fn list_credentials_for_user(
        &self,
        user_id: AccountId,
    ) -> Result<Vec<WebAuthnCredential>, WebAuthnError>;

    async fn find_credential_by_id(
        &self,
        credential_id: &[u8],
    ) -> Result<Option<WebAuthnCredential>, WebAuthnError>;

    /// Update monotonic `sign_count` and `last_used_at`.
    /// Rejects non-zero counter regressions (`new_sign_count <= existing` when `existing > 0`).
    async fn update_sign_count(
        &self,
        credential_id: &[u8],
        new_sign_count: u32,
        used_at_ms: u64,
    ) -> Result<(), WebAuthnError>;

    async fn delete_credential(&self, user_id: AccountId, id: Uuid) -> Result<bool, WebAuthnError>;

    async fn create_challenge(
        &self,
        input: &NewWebAuthnChallenge,
    ) -> Result<WebAuthnChallenge, WebAuthnError>;

    /// Atomically consume a matching challenge if unconsumed and unexpired (`now_ms < expires_at_ms`).
    async fn consume_challenge(
        &self,
        challenge: &[u8],
        expected_purpose: WebAuthnPurpose,
        expected_rp_id: &str,
        now_ms: u64,
    ) -> Result<WebAuthnChallenge, WebAuthnError>;
}

fn validate_credential_input(input: &NewWebAuthnCredential) -> Result<(), WebAuthnError> {
    if input.credential_id.is_empty()
        || input.public_key_cose.is_empty()
        || input.label.chars().count() > 64
    {
        return Err(WebAuthnError::InvalidInput);
    }
    Ok(())
}

fn validate_challenge_input(input: &NewWebAuthnChallenge) -> Result<(), WebAuthnError> {
    let rp_len = input.rp_id.chars().count();
    if input.challenge.is_empty()
        || !(1..=255).contains(&rp_len)
        || input.expires_at_ms <= input.created_at_ms
    {
        return Err(WebAuthnError::InvalidInput);
    }
    Ok(())
}

fn counter_progressed(existing: u32, next: u32) -> bool {
    // WebAuthn spec: if both counters are 0, authenticator does not support signature counters.
    // Once a non-zero counter has been observed, any non-increasing counter is a clone/replay signal.
    if existing == 0 { true } else { next > existing }
}

/// In-memory [`WebAuthnStore`] for deterministic unit and contract testing.
#[derive(Debug, Default)]
pub struct MemoryWebAuthnStore {
    credentials: Mutex<Vec<WebAuthnCredential>>,
    challenges: Mutex<Vec<WebAuthnChallenge>>,
}

#[async_trait]
impl WebAuthnStore for MemoryWebAuthnStore {
    async fn insert_credential(
        &self,
        input: &NewWebAuthnCredential,
    ) -> Result<WebAuthnCredential, WebAuthnError> {
        validate_credential_input(input)?;
        let mut creds = self
            .credentials
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if creds.iter().any(|c| c.credential_id == input.credential_id) {
            return Err(WebAuthnError::Duplicate);
        }
        let row = WebAuthnCredential {
            id: Uuid::new_v4(),
            user_id: input.user_id,
            credential_id: input.credential_id.clone(),
            public_key_cose: input.public_key_cose.clone(),
            sign_count: input.sign_count,
            transports: input.transports.clone(),
            aaguid: input.aaguid,
            backup_eligible: input.backup_eligible,
            backup_state: input.backup_state,
            label: input.label.clone(),
            created_at_ms: input.created_at_ms,
            last_used_at_ms: None,
        };
        creds.push(row.clone());
        Ok(row)
    }

    async fn list_credentials_for_user(
        &self,
        user_id: AccountId,
    ) -> Result<Vec<WebAuthnCredential>, WebAuthnError> {
        let creds = self
            .credentials
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut out: Vec<WebAuthnCredential> = creds
            .iter()
            .filter(|c| c.user_id == user_id)
            .cloned()
            .collect();
        out.sort_by_key(|c| std::cmp::Reverse(c.created_at_ms));
        Ok(out)
    }

    async fn find_credential_by_id(
        &self,
        credential_id: &[u8],
    ) -> Result<Option<WebAuthnCredential>, WebAuthnError> {
        let creds = self
            .credentials
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Ok(creds
            .iter()
            .find(|c| c.credential_id == credential_id)
            .cloned())
    }

    async fn update_sign_count(
        &self,
        credential_id: &[u8],
        new_sign_count: u32,
        used_at_ms: u64,
    ) -> Result<(), WebAuthnError> {
        let mut creds = self
            .credentials
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let cred = creds
            .iter_mut()
            .find(|c| c.credential_id == credential_id)
            .ok_or(WebAuthnError::NotFound)?;
        if !counter_progressed(cred.sign_count, new_sign_count) {
            return Err(WebAuthnError::SignCountRegression);
        }
        cred.sign_count = new_sign_count;
        cred.last_used_at_ms = Some(used_at_ms);
        Ok(())
    }

    async fn delete_credential(&self, user_id: AccountId, id: Uuid) -> Result<bool, WebAuthnError> {
        let mut creds = self
            .credentials
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let before = creds.len();
        creds.retain(|c| !(c.id == id && c.user_id == user_id));
        Ok(creds.len() < before)
    }

    async fn create_challenge(
        &self,
        input: &NewWebAuthnChallenge,
    ) -> Result<WebAuthnChallenge, WebAuthnError> {
        validate_challenge_input(input)?;
        let mut chals = self
            .challenges
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if chals.iter().any(|c| c.challenge == input.challenge) {
            return Err(WebAuthnError::Duplicate);
        }
        let row = WebAuthnChallenge {
            id: Uuid::new_v4(),
            user_id: input.user_id,
            purpose: input.purpose,
            challenge: input.challenge.clone(),
            rp_id: input.rp_id.clone(),
            expires_at_ms: input.expires_at_ms,
            consumed_at_ms: None,
            created_at_ms: input.created_at_ms,
        };
        chals.push(row.clone());
        Ok(row)
    }

    async fn consume_challenge(
        &self,
        challenge: &[u8],
        expected_purpose: WebAuthnPurpose,
        expected_rp_id: &str,
        now_ms: u64,
    ) -> Result<WebAuthnChallenge, WebAuthnError> {
        let mut chals = self
            .challenges
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let row = chals
            .iter_mut()
            .find(|c| c.challenge == challenge)
            .ok_or(WebAuthnError::NotFound)?;
        if row.consumed_at_ms.is_some()
            || now_ms >= row.expires_at_ms
            || row.purpose != expected_purpose
            || row.rp_id != expected_rp_id
        {
            return Err(WebAuthnError::ChallengeInvalid);
        }
        row.consumed_at_ms = Some(now_ms);
        Ok(row.clone())
    }
}

/// PostgreSQL-backed [`WebAuthnStore`] operating on `auth.webauthn_credentials`
/// and `auth.webauthn_challenges`.
#[derive(Clone, Debug)]
pub struct PgWebAuthnStore {
    pool: PgPool,
}

impl PgWebAuthnStore {
    #[must_use]
    pub const fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn to_time(ms: u64) -> OffsetDateTime {
    let nanos = i128::from(ms) * 1_000_000;
    OffsetDateTime::from_unix_timestamp_nanos(nanos).unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

fn to_ms(at: OffsetDateTime) -> u64 {
    u64::try_from(at.unix_timestamp_nanos() / 1_000_000).unwrap_or(0)
}

fn pg_fail(error: sqlx::Error) -> WebAuthnError {
    match &error {
        sqlx::Error::RowNotFound => WebAuthnError::NotFound,
        sqlx::Error::Database(db) if db.is_unique_violation() => WebAuthnError::Duplicate,
        sqlx::Error::Database(db) if db.is_check_violation() => WebAuthnError::InvalidInput,
        _ => WebAuthnError::Unavailable,
    }
}

fn credential_from_row(row: &PgRow) -> Result<WebAuthnCredential, WebAuthnError> {
    let sign_i64: i64 = row.try_get("sign_count").map_err(pg_fail)?;
    let sign_count = u32::try_from(sign_i64).map_err(|_| WebAuthnError::Unavailable)?;
    let created: OffsetDateTime = row.try_get("created_at").map_err(pg_fail)?;
    let last_used: Option<OffsetDateTime> = row.try_get("last_used_at").map_err(pg_fail)?;
    Ok(WebAuthnCredential {
        id: row.try_get("id").map_err(pg_fail)?,
        user_id: AccountId(row.try_get("user_id").map_err(pg_fail)?),
        credential_id: row.try_get("credential_id").map_err(pg_fail)?,
        public_key_cose: row.try_get("public_key_cose").map_err(pg_fail)?,
        sign_count,
        transports: row.try_get("transports").map_err(pg_fail)?,
        aaguid: row.try_get("aaguid").map_err(pg_fail)?,
        backup_eligible: row.try_get("backup_eligible").map_err(pg_fail)?,
        backup_state: row.try_get("backup_state").map_err(pg_fail)?,
        label: row.try_get("label").map_err(pg_fail)?,
        created_at_ms: to_ms(created),
        last_used_at_ms: last_used.map(to_ms),
    })
}

fn challenge_from_row(row: &PgRow) -> Result<WebAuthnChallenge, WebAuthnError> {
    let purpose_word: String = row.try_get("purpose").map_err(pg_fail)?;
    let purpose = WebAuthnPurpose::from_word(&purpose_word).ok_or(WebAuthnError::Unavailable)?;
    let user_uuid: Option<Uuid> = row.try_get("user_id").map_err(pg_fail)?;
    let expires: OffsetDateTime = row.try_get("expires_at").map_err(pg_fail)?;
    let consumed: Option<OffsetDateTime> = row.try_get("consumed_at").map_err(pg_fail)?;
    let created: OffsetDateTime = row.try_get("created_at").map_err(pg_fail)?;
    Ok(WebAuthnChallenge {
        id: row.try_get("id").map_err(pg_fail)?,
        user_id: user_uuid.map(AccountId),
        purpose,
        challenge: row.try_get("challenge").map_err(pg_fail)?,
        rp_id: row.try_get("rp_id").map_err(pg_fail)?,
        expires_at_ms: to_ms(expires),
        consumed_at_ms: consumed.map(to_ms),
        created_at_ms: to_ms(created),
    })
}

const CREDENTIAL_COLS: &str = "id, user_id, credential_id, public_key_cose, sign_count, \
    transports, aaguid, backup_eligible, backup_state, label, created_at, last_used_at";

const CHALLENGE_COLS: &str =
    "id, user_id, purpose, challenge, rp_id, expires_at, consumed_at, created_at";

#[async_trait]
impl WebAuthnStore for PgWebAuthnStore {
    async fn insert_credential(
        &self,
        input: &NewWebAuthnCredential,
    ) -> Result<WebAuthnCredential, WebAuthnError> {
        validate_credential_input(input)?;
        let query = format!(
            "insert into auth.webauthn_credentials \
             (user_id, credential_id, public_key_cose, sign_count, transports, aaguid, \
              backup_eligible, backup_state, label, created_at) \
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
             returning {CREDENTIAL_COLS}"
        );
        let row = sqlx::query(&query)
            .bind(input.user_id.0)
            .bind(&input.credential_id)
            .bind(&input.public_key_cose)
            .bind(i64::from(input.sign_count))
            .bind(&input.transports)
            .bind(input.aaguid)
            .bind(input.backup_eligible)
            .bind(input.backup_state)
            .bind(&input.label)
            .bind(to_time(input.created_at_ms))
            .fetch_one(&self.pool)
            .await
            .map_err(pg_fail)?;
        credential_from_row(&row)
    }

    async fn list_credentials_for_user(
        &self,
        user_id: AccountId,
    ) -> Result<Vec<WebAuthnCredential>, WebAuthnError> {
        let query = format!(
            "select {CREDENTIAL_COLS} from auth.webauthn_credentials \
             where user_id = $1 order by created_at desc"
        );
        let rows = sqlx::query(&query)
            .bind(user_id.0)
            .fetch_all(&self.pool)
            .await
            .map_err(pg_fail)?;
        rows.iter().map(credential_from_row).collect()
    }

    async fn find_credential_by_id(
        &self,
        credential_id: &[u8],
    ) -> Result<Option<WebAuthnCredential>, WebAuthnError> {
        let query = format!(
            "select {CREDENTIAL_COLS} from auth.webauthn_credentials where credential_id = $1"
        );
        let row = sqlx::query(&query)
            .bind(credential_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(pg_fail)?;
        row.as_ref().map(credential_from_row).transpose()
    }

    async fn update_sign_count(
        &self,
        credential_id: &[u8],
        new_sign_count: u32,
        used_at_ms: u64,
    ) -> Result<(), WebAuthnError> {
        let mut tx = self.pool.begin().await.map_err(pg_fail)?;
        let existing: Option<i64> = sqlx::query_scalar(
            "select sign_count from auth.webauthn_credentials where credential_id = $1 for update",
        )
        .bind(credential_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(pg_fail)?;
        let Some(existing_i64) = existing else {
            return Err(WebAuthnError::NotFound);
        };
        let existing_u32 = u32::try_from(existing_i64).map_err(|_| WebAuthnError::Unavailable)?;
        if !counter_progressed(existing_u32, new_sign_count) {
            return Err(WebAuthnError::SignCountRegression);
        }
        sqlx::query(
            "update auth.webauthn_credentials \
             set sign_count = $2, last_used_at = $3 \
             where credential_id = $1",
        )
        .bind(credential_id)
        .bind(i64::from(new_sign_count))
        .bind(to_time(used_at_ms))
        .execute(&mut *tx)
        .await
        .map_err(pg_fail)?;
        tx.commit().await.map_err(pg_fail)?;
        Ok(())
    }

    async fn delete_credential(&self, user_id: AccountId, id: Uuid) -> Result<bool, WebAuthnError> {
        let res =
            sqlx::query("delete from auth.webauthn_credentials where id = $1 and user_id = $2")
                .bind(id)
                .bind(user_id.0)
                .execute(&self.pool)
                .await
                .map_err(pg_fail)?;
        Ok(res.rows_affected() > 0)
    }

    async fn create_challenge(
        &self,
        input: &NewWebAuthnChallenge,
    ) -> Result<WebAuthnChallenge, WebAuthnError> {
        validate_challenge_input(input)?;
        let query = format!(
            "insert into auth.webauthn_challenges \
             (user_id, purpose, challenge, rp_id, expires_at, created_at) \
             values ($1, $2, $3, $4, $5, $6) \
             returning {CHALLENGE_COLS}"
        );
        let row = sqlx::query(&query)
            .bind(input.user_id.map(|a| a.0))
            .bind(input.purpose.word())
            .bind(&input.challenge)
            .bind(&input.rp_id)
            .bind(to_time(input.expires_at_ms))
            .bind(to_time(input.created_at_ms))
            .fetch_one(&self.pool)
            .await
            .map_err(pg_fail)?;
        challenge_from_row(&row)
    }

    async fn consume_challenge(
        &self,
        challenge: &[u8],
        expected_purpose: WebAuthnPurpose,
        expected_rp_id: &str,
        now_ms: u64,
    ) -> Result<WebAuthnChallenge, WebAuthnError> {
        let query = format!(
            "update auth.webauthn_challenges \
             set consumed_at = $4 \
             where challenge = $1 \
               and purpose = $2 \
               and rp_id = $3 \
               and consumed_at is null \
               and expires_at > $4 \
             returning {CHALLENGE_COLS}"
        );
        let row = sqlx::query(&query)
            .bind(challenge)
            .bind(expected_purpose.word())
            .bind(expected_rp_id)
            .bind(to_time(now_ms))
            .fetch_optional(&self.pool)
            .await
            .map_err(pg_fail)?;
        row.as_ref()
            .map(challenge_from_row)
            .transpose()?
            .ok_or(WebAuthnError::ChallengeInvalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::token::new_account_id;

    #[tokio::test]
    async fn credential_lifecycle_and_sign_count_monotonicity() {
        let store = MemoryWebAuthnStore::default();
        let user = new_account_id();
        let other_user = new_account_id();
        let now = 1_700_000_000_000_u64;

        let created = store
            .insert_credential(&NewWebAuthnCredential {
                user_id: user,
                credential_id: vec![1, 2, 3, 4],
                public_key_cose: vec![0xa5, 0x01, 0x02],
                sign_count: 1,
                transports: vec!["internal".to_owned(), "hybrid".to_owned()],
                aaguid: Some(Uuid::nil()),
                backup_eligible: true,
                backup_state: true,
                label: "MacBook Passkey".to_owned(),
                created_at_ms: now,
            })
            .await
            .unwrap();

        // Duplicate credential_id rejected.
        assert_eq!(
            store
                .insert_credential(&NewWebAuthnCredential {
                    user_id: user,
                    credential_id: vec![1, 2, 3, 4],
                    public_key_cose: vec![0xa5],
                    sign_count: 1,
                    transports: Vec::new(),
                    aaguid: None,
                    backup_eligible: false,
                    backup_state: false,
                    label: "Dup".to_owned(),
                    created_at_ms: now,
                })
                .await,
            Err(WebAuthnError::Duplicate)
        );

        let list = store.list_credentials_for_user(user).await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].label, "MacBook Passkey");

        // Monotonic counter update succeeds, regression fails.
        store
            .update_sign_count(&[1, 2, 3, 4], 2, now + 5_000)
            .await
            .unwrap();
        assert_eq!(
            store.update_sign_count(&[1, 2, 3, 4], 2, now + 6_000).await,
            Err(WebAuthnError::SignCountRegression)
        );

        // User-scoped delete prevents cross-account deletion.
        assert!(
            !store
                .delete_credential(other_user, created.id)
                .await
                .unwrap()
        );
        assert!(store.delete_credential(user, created.id).await.unwrap());
        assert!(
            store
                .find_credential_by_id(&[1, 2, 3, 4])
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn challenge_is_single_use_and_checks_purpose_rpid_and_expiry() {
        let store = MemoryWebAuthnStore::default();
        let user = new_account_id();
        let now = 1_700_000_000_000_u64;

        store
            .create_challenge(&NewWebAuthnChallenge {
                user_id: Some(user),
                purpose: WebAuthnPurpose::Authentication,
                challenge: vec![9, 8, 7, 6],
                rp_id: "streams.example".to_owned(),
                expires_at_ms: now + 60_000,
                created_at_ms: now,
            })
            .await
            .unwrap();

        // Wrong purpose / wrong RP rejected without consuming.
        assert_eq!(
            store
                .consume_challenge(
                    &[9, 8, 7, 6],
                    WebAuthnPurpose::StepUp,
                    "streams.example",
                    now + 100
                )
                .await,
            Err(WebAuthnError::ChallengeInvalid)
        );
        assert_eq!(
            store
                .consume_challenge(
                    &[9, 8, 7, 6],
                    WebAuthnPurpose::Authentication,
                    "evil.example",
                    now + 100
                )
                .await,
            Err(WebAuthnError::ChallengeInvalid)
        );

        // Valid consume succeeds once, second consume fails (single-use).
        let consumed = store
            .consume_challenge(
                &[9, 8, 7, 6],
                WebAuthnPurpose::Authentication,
                "streams.example",
                now + 1_000,
            )
            .await
            .unwrap();
        assert_eq!(consumed.consumed_at_ms, Some(now + 1_000));
        assert_eq!(
            store
                .consume_challenge(
                    &[9, 8, 7, 6],
                    WebAuthnPurpose::Authentication,
                    "streams.example",
                    now + 2_000,
                )
                .await,
            Err(WebAuthnError::ChallengeInvalid)
        );

        // Expired challenge fails.
        store
            .create_challenge(&NewWebAuthnChallenge {
                user_id: None,
                purpose: WebAuthnPurpose::Registration,
                challenge: vec![1, 1, 1],
                rp_id: "streams.example".to_owned(),
                expires_at_ms: now + 1_000,
                created_at_ms: now,
            })
            .await
            .unwrap();
        assert_eq!(
            store
                .consume_challenge(
                    &[1, 1, 1],
                    WebAuthnPurpose::Registration,
                    "streams.example",
                    now + 1_000,
                )
                .await,
            Err(WebAuthnError::ChallengeInvalid)
        );
    }
}
