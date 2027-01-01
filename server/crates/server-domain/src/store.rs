//! Everything the accounts need from a database. Postgres in production, memory in tests.

use async_trait::async_trait;

pub use crate::error::StoreError;
use crate::pin::{PinCheck, PinOutcome};
use crate::profile::{
    AccountId, NewAccount, Profile, ProfileId, ProfileLimitsRow, ProfilePatch, SessionId,
};
use crate::session::{Consent, DeviceSession};
use crate::token::TokenHash;

/// One device sign in waiting for approval. Only the hash of the device code is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceCodeRow {
    pub device_hash: TokenHash,
    pub user_code: String,
    pub device_name: String,
    /// Set when a signed in person approved it.
    pub account: Option<AccountId>,
    pub denied: bool,
    pub last_poll_ms: Option<u64>,
    pub expires_ms: u64,
}

/// Names of a person.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountNames {
    pub first_name: String,
    pub last_name: String,
}

/// What a device says about itself when it starts: which session and account it belongs to, the key
/// the device keeps for itself, and its capability card. The key names the device across sessions,
/// so it is written where the card is written and nowhere else.
#[derive(Clone, Copy, Debug)]
pub struct DeviceCard<'a> {
    pub session: SessionId,
    pub account: AccountId,
    pub device_key: &'a str,
    pub card_hash: &'a str,
    pub card: Option<&'a serde_json::Value>,
}

/// A store result.
pub type StoreResult<T> = Result<T, StoreError>;

/// The rows behind accounts. Each method is one transaction, so rules that need a lock (profile
/// limit, PIN counter) stay safe under parallel calls.
#[async_trait]
pub trait AccountStore: Send + Sync {
    /// Details, main profile and Kids profile of a new account, in one write.
    async fn create_account(&self, account: &NewAccount, profiles: &[Profile]) -> StoreResult<()>;
    /// Write a new session.
    async fn insert_session(&self, session: &DeviceSession) -> StoreResult<()>;
    /// The session holding this access token.
    async fn session_by_access(&self, hash: &TokenHash) -> StoreResult<Option<DeviceSession>>;
    /// One session by id.
    async fn session(&self, id: SessionId) -> StoreResult<Option<DeviceSession>>;
    /// One session of an account, to say who is asking. A store may answer from memory as long as
    /// nothing it wrote or heard of touched the row, so a rotation of tokens reads `session`.
    async fn known_session(
        &self,
        account: AccountId,
        id: SessionId,
    ) -> StoreResult<Option<DeviceSession>> {
        let found = self.session(id).await?;
        Ok(found.filter(|session| session.account == account))
    }
    /// Write only the token fields and last seen of a session, and only while the row still holds
    /// the two refresh hashes that were read. Each field group has its own write, so a refresh
    /// racing a profile change or a consent change loses neither. `false` means another refresh of
    /// this session wrote first, so this caller's snapshot is stale and nothing was written.
    async fn update_tokens(
        &self,
        session: &DeviceSession,
        from_current: &TokenHash,
        from_next: &TokenHash,
    ) -> StoreResult<bool>;
    /// Write the active profile of a session. Nothing else writes it.
    async fn set_active_profile(
        &self,
        session: SessionId,
        profile: ProfileId,
        at_ms: u64,
    ) -> StoreResult<()>;
    /// Record a step up on a session.
    async fn set_step_up(&self, session: SessionId, at_ms: u64, method: &str) -> StoreResult<()>;
    /// Remove a session of this account. `false` when this account holds no such session.
    async fn delete_session(&self, account: AccountId, id: SessionId) -> StoreResult<bool>;
    /// Remove every session of this account.
    async fn delete_sessions(&self, account: AccountId) -> StoreResult<()>;
    /// Remove every session of this account but one, in a single statement. Signing out the other
    /// devices must not go through `sessions_of`, which answers at most a screenful.
    async fn delete_other_sessions(&self, account: AccountId, keep: SessionId) -> StoreResult<()>;
    /// Sessions of an account, newest use first, at most a screenful.
    async fn sessions_of(&self, account: AccountId) -> StoreResult<Vec<DeviceSession>>;
    /// One profile of an account.
    async fn profile(&self, account: AccountId, id: ProfileId) -> StoreResult<Option<Profile>>;
    /// Profiles of an account in sort order.
    async fn profiles_of(&self, account: AccountId) -> StoreResult<Vec<Profile>>;
    /// Add a profile under the account lock, refusing past `max`.
    async fn insert_profile(&self, profile: &Profile, max: u32) -> StoreResult<()>;
    /// Change names, picture or kind.
    async fn update_profile(
        &self,
        account: AccountId,
        id: ProfileId,
        patch: &ProfilePatch,
    ) -> StoreResult<Profile>;
    /// Delete a profile. Clears the active profile of every session that held it.
    async fn delete_profile(&self, account: AccountId, id: ProfileId) -> StoreResult<()>;
    /// Move the main flag in one transaction.
    async fn set_main_profile(&self, account: AccountId, id: ProfileId) -> StoreResult<()>;
    /// Run a PIN check under the row lock. `decide` is `pin::decide`; the store writes its answer.
    async fn pin_attempt(&self, profile: ProfileId, check: PinCheck<'_>)
    -> StoreResult<PinOutcome>;
    /// Store a PIN hash, or clear it with `None`, while the profile is this account's. Keeps
    /// `has_pin` in step.
    async fn set_pin(
        &self,
        account: AccountId,
        profile: ProfileId,
        hash: Option<String>,
    ) -> StoreResult<()>;
    /// Write age limit and blocked names. Only the step up command reaches this.
    async fn set_limits(
        &self,
        account: AccountId,
        profile: ProfileId,
        limits: &ProfileLimitsRow,
    ) -> StoreResult<()>;
    /// Set consent on one session, and name the profile it is in, as the row says in that same
    /// write.
    async fn set_consent(
        &self,
        session: SessionId,
        consent: Consent,
    ) -> StoreResult<Option<ProfileId>>;
    /// Add a row to the audit log.
    async fn log_event(&self, account: AccountId, event: &str) -> StoreResult<()>;
    /// The newest audit rows of an account.
    async fn events_of(&self, account: AccountId, limit: usize) -> StoreResult<Vec<String>>;
    /// The names of an account.
    async fn names(&self, account: AccountId) -> StoreResult<AccountNames>;
    /// Whether this account holder lets a profile of theirs be moved to another account:
    /// `account_details.profile_transfer`, which is true until it is turned off. An account with
    /// no details row counts as allowing it, which is the column's default.
    async fn profile_transfer_allowed(&self, account: AccountId) -> StoreResult<bool>;
    /// Change the names of an account, and the main profile's name when `main` says so.
    async fn set_names(
        &self,
        account: AccountId,
        names: &AccountNames,
        main: Option<(ProfileId, String)>,
    ) -> StoreResult<()>;
    /// Remove the account's rows. Deleting the auth row cascades in Postgres.
    async fn delete_account(&self, account: AccountId) -> StoreResult<()>;
    /// Move a profile to another account, clearing it from sessions that held it. The PIN and the
    /// automatic Kids flag are cleared in the same transaction as the move: the PIN belongs to the
    /// account that set it, the flag is one per account, and a refused move must leave both as
    /// they were.
    async fn move_profile(
        &self,
        from: AccountId,
        profile: ProfileId,
        to: AccountId,
        max: u32,
    ) -> StoreResult<()>;
    /// Keep a waiting device sign in.
    async fn insert_device_code(&self, row: &DeviceCodeRow) -> StoreResult<()>;
    /// A waiting sign in by the hash of its device code.
    async fn device_code(&self, hash: &TokenHash) -> StoreResult<Option<DeviceCodeRow>>;
    /// A waiting sign in by the code a person types.
    async fn device_code_by_user(&self, user_code: &str) -> StoreResult<Option<DeviceCodeRow>>;
    /// Note the time of a poll. It writes nothing else, so a poll that read the row before an
    /// answer arrived cannot wipe that answer.
    async fn note_device_poll(&self, hash: &TokenHash, at_ms: u64) -> StoreResult<()>;
    /// Give a waiting sign in to an account. False when the row was already decided or is gone,
    /// and of two people at once only one gets true.
    async fn approve_device_code(&self, hash: &TokenHash, account: AccountId) -> StoreResult<bool>;
    /// Refuse a waiting sign in, on the same terms as approving it.
    async fn deny_device_code(&self, hash: &TokenHash) -> StoreResult<bool>;
    /// Remove a waiting sign in. `true` only for the caller that removed it, so of two polls on
    /// one approved code only one goes on to open a session.
    async fn delete_device_code(&self, hash: &TokenHash) -> StoreResult<bool>;
    /// Delete what has lapsed: sessions unused since a time, audit rows older than a time, and
    /// device codes past their life.
    async fn prune(
        &self,
        idle_before_ms: u64,
        events_before_ms: u64,
        now_ms: u64,
    ) -> StoreResult<u64>;
    /// The device card of a session, as sent.
    async fn card(&self, session: SessionId) -> StoreResult<Option<serde_json::Value>>;
    /// Save what a device said about itself, the card as opaque JSON, returning true when the hash
    /// is new.
    async fn save_card(&self, seen: &DeviceCard<'_>) -> StoreResult<bool>;
}
