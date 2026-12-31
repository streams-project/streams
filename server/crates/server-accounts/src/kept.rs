//! An account store that remembers who a token belongs to and what a profile may see, so a signed-in
//! request does not ask the database who is asking.
//!
//! A kept row is never used after a write this server made or heard of (see [`Epochs`]): a device
//! signed out, a profile's limits or a moved profile hold from the next request on, as they did
//! when every request read them. How long a token still lasts is judged by the door each time.

use std::hash::Hash;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use moka::sync::Cache;
use server_domain::epochs::Epochs;
use server_domain::pin::{PinCheck, PinOutcome};
use server_domain::profile::{
    AccountId, NewAccount, Profile, ProfileId, ProfileLimitsRow, ProfilePatch, SessionId,
};
use server_domain::session::{Consent, DeviceSession};
use server_domain::store::{AccountNames, AccountStore, DeviceCard, DeviceCodeRow, StoreResult};
use server_domain::token::TokenHash;

/// Every row is read again after this long at the latest, for a change made by hand in the database.
const KEPT_AT_MOST: Duration = Duration::from_secs(5 * 60);
/// Most sessions and profiles kept.
const KEPT: u64 = 8192;

/// Whose rows a write changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Who {
    /// Every session and profile of the account.
    Account(AccountId),
    Session(SessionId),
    Profile(ProfileId),
}

/// The epochs of the account and of the row itself, both taken when the row was read.
type ReadUnder = [u64; 2];

/// A store in front of another, answering from memory what has not changed.
pub struct KeptAccounts {
    store: Arc<dyn AccountStore>,
    epochs: Epochs,
    sessions: Cache<TokenHash, (ReadUnder, DeviceSession)>,
    /// The same rows by id, which is all a signed token names.
    sessions_by_id: Cache<SessionId, (ReadUnder, DeviceSession)>,
    profiles: Cache<ProfileId, (ReadUnder, Profile)>,
}

/// Milliseconds since this server first asked, on a clock that never goes back.
#[must_use]
pub fn ticks() -> u64 {
    static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);
    u64::try_from(STARTED.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn cache<K: Hash + Eq + Send + Sync + 'static, V: Clone + Send + Sync + 'static>() -> Cache<K, V> {
    Cache::builder()
        .max_capacity(KEPT)
        .time_to_live(KEPT_AT_MOST)
        .build()
}

impl std::fmt::Debug for KeptAccounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeptAccounts")
    }
}

impl KeptAccounts {
    /// Keep what this store answers.
    #[must_use]
    pub fn new(store: Arc<dyn AccountStore>) -> Self {
        Self {
            store,
            epochs: Epochs::new(ticks),
            sessions: cache(),
            sessions_by_id: cache(),
            profiles: cache(),
        }
    }

    /// Something outside this store wrote to this session.
    pub fn wrote_session(&self, session: SessionId) {
        self.epochs.wrote(&Who::Session(session));
    }

    /// Something outside this store wrote to this account, its sessions or its profiles.
    pub fn wrote_account(&self, account: AccountId) {
        self.epochs.wrote(&Who::Account(account));
    }

    /// Something outside this store wrote to this profile.
    pub fn wrote_profile(&self, profile: ProfileId) {
        self.epochs.wrote(&Who::Profile(profile));
    }

    /// Say whether writes made elsewhere reach this store. While they do not, every question goes
    /// to the store behind it.
    pub fn listen(&self, heard: bool) {
        self.epochs.listen(heard);
    }

    fn now_of(&self, account: AccountId, row: Who) -> Option<ReadUnder> {
        Some([
            self.epochs.now_of(&Who::Account(account))?,
            self.epochs.now_of(&row)?,
        ])
    }

    fn writing<const N: usize>(&self, who: [Who; N]) -> Writing<'_, N> {
        Writing {
            epochs: &self.epochs,
            who,
            ended: false,
        }
    }
}

/// One write in progress. Whatever way it ends, the epochs it touches move.
struct Writing<'a, const N: usize> {
    epochs: &'a Epochs,
    who: [Who; N],
    ended: bool,
}

impl<const N: usize> Writing<'_, N> {
    /// The store answered, for good or ill.
    fn ended(mut self) {
        self.ended = true;
    }
}

impl<const N: usize> Drop for Writing<'_, N> {
    /// A write dropped before it ended may still land, so its rows are not kept for a while.
    fn drop(&mut self) {
        for who in &self.who {
            if self.ended {
                self.epochs.wrote(who);
            } else {
                self.epochs.unsure(who);
            }
        }
    }
}

/// A bulk deletion whose affected sessions are not named individually.
struct WritingAll<'a> {
    epochs: &'a Epochs,
    skip: bool,
}

impl Drop for WritingAll<'_> {
    fn drop(&mut self) {
        if !self.skip {
            self.epochs.wrote_all();
        }
    }
}

#[async_trait]
impl AccountStore for KeptAccounts {
    async fn session_by_access(&self, hash: &TokenHash) -> StoreResult<Option<DeviceSession>> {
        if let Some((read_under, session)) = self.sessions.get(hash)
            && self.now_of(session.account, Who::Session(session.id)) == Some(read_under)
        {
            return Ok(Some(session));
        }
        // Whose session this is comes out of the read, so the epoch before it is everybody's.
        let before = self.epochs.any();
        let found = self.store.session_by_access(hash).await?;
        if let Some(session) = &found
            && let Some(now) = self.now_of(session.account, Who::Session(session.id))
            && self.epochs.any() == before
        {
            self.sessions.insert(*hash, (now, session.clone()));
        }
        Ok(found)
    }

    async fn known_session(
        &self,
        account: AccountId,
        id: SessionId,
    ) -> StoreResult<Option<DeviceSession>> {
        let now = self.now_of(account, Who::Session(id));
        if let Some((read_under, session)) = self.sessions_by_id.get(&id)
            && Some(read_under) == now
            && session.account == account
        {
            return Ok(Some(session));
        }
        let found = self.store.known_session(account, id).await?;
        if let (Some(now), Some(session)) = (now, &found) {
            self.sessions_by_id.insert(id, (now, session.clone()));
        }
        Ok(found)
    }

    async fn profile(&self, account: AccountId, id: ProfileId) -> StoreResult<Option<Profile>> {
        let now = self.now_of(account, Who::Profile(id));
        if let Some((read_under, profile)) = self.profiles.get(&id)
            && Some(read_under) == now
            && profile.account == account
        {
            return Ok(Some(profile));
        }
        let found = self.store.profile(account, id).await?;
        if let (Some(now), Some(profile)) = (now, &found) {
            self.profiles.insert(id, (now, profile.clone()));
        }
        Ok(found)
    }

    async fn create_account(&self, account: &NewAccount, profiles: &[Profile]) -> StoreResult<()> {
        self.store.create_account(account, profiles).await
    }

    async fn insert_session(&self, session: &DeviceSession) -> StoreResult<()> {
        self.store.insert_session(session).await
    }

    async fn session(&self, id: SessionId) -> StoreResult<Option<DeviceSession>> {
        self.store.session(id).await
    }

    async fn update_tokens(
        &self,
        session: &DeviceSession,
        from_current: &TokenHash,
        from_next: &TokenHash,
    ) -> StoreResult<bool> {
        let writing = self.writing([Who::Session(session.id)]);
        let done = self
            .store
            .update_tokens(session, from_current, from_next)
            .await;
        writing.ended();
        done
    }

    async fn set_active_profile(
        &self,
        session: SessionId,
        profile: ProfileId,
        at_ms: u64,
    ) -> StoreResult<()> {
        let writing = self.writing([Who::Session(session)]);
        let done = self.store.set_active_profile(session, profile, at_ms).await;
        writing.ended();
        done
    }

    async fn set_step_up(&self, session: SessionId, at_ms: u64, method: &str) -> StoreResult<()> {
        let writing = self.writing([Who::Session(session)]);
        let done = self.store.set_step_up(session, at_ms, method).await;
        writing.ended();
        done
    }

    async fn delete_session(&self, account: AccountId, id: SessionId) -> StoreResult<bool> {
        let writing = self.writing([Who::Session(id)]);
        let done = self.store.delete_session(account, id).await;
        writing.ended();
        done
    }

    async fn delete_sessions(&self, account: AccountId) -> StoreResult<()> {
        let writing = self.writing([Who::Account(account)]);
        let done = self.store.delete_sessions(account).await;
        writing.ended();
        done
    }

    async fn delete_other_sessions(&self, account: AccountId, keep: SessionId) -> StoreResult<()> {
        let writing = self.writing([Who::Account(account)]);
        let done = self.store.delete_other_sessions(account, keep).await;
        writing.ended();
        done
    }

    async fn sessions_of(&self, account: AccountId) -> StoreResult<Vec<DeviceSession>> {
        self.store.sessions_of(account).await
    }

    async fn profiles_of(&self, account: AccountId) -> StoreResult<Vec<Profile>> {
        self.store.profiles_of(account).await
    }

    async fn insert_profile(&self, profile: &Profile, max: u32) -> StoreResult<()> {
        self.store.insert_profile(profile, max).await
    }

    async fn update_profile(
        &self,
        account: AccountId,
        id: ProfileId,
        patch: &ProfilePatch,
    ) -> StoreResult<Profile> {
        let writing = self.writing([Who::Account(account)]);
        let done = self.store.update_profile(account, id, patch).await;
        writing.ended();
        done
    }

    async fn delete_profile(&self, account: AccountId, id: ProfileId) -> StoreResult<()> {
        let writing = self.writing([Who::Account(account)]);
        let done = self.store.delete_profile(account, id).await;
        writing.ended();
        done
    }

    async fn set_main_profile(&self, account: AccountId, id: ProfileId) -> StoreResult<()> {
        let writing = self.writing([Who::Account(account)]);
        let done = self.store.set_main_profile(account, id).await;
        writing.ended();
        done
    }

    async fn pin_attempt(
        &self,
        profile: ProfileId,
        check: PinCheck<'_>,
    ) -> StoreResult<PinOutcome> {
        self.store.pin_attempt(profile, check).await
    }

    async fn set_pin(
        &self,
        account: AccountId,
        profile: ProfileId,
        hash: Option<String>,
    ) -> StoreResult<()> {
        let writing = self.writing([Who::Profile(profile)]);
        let done = self.store.set_pin(account, profile, hash).await;
        writing.ended();
        done
    }

    async fn set_limits(
        &self,
        account: AccountId,
        profile: ProfileId,
        limits: &ProfileLimitsRow,
    ) -> StoreResult<()> {
        let writing = self.writing([Who::Account(account)]);
        let done = self.store.set_limits(account, profile, limits).await;
        writing.ended();
        done
    }

    async fn set_consent(
        &self,
        session: SessionId,
        consent: Consent,
    ) -> StoreResult<Option<ProfileId>> {
        let writing = self.writing([Who::Session(session)]);
        let done = self.store.set_consent(session, consent).await;
        writing.ended();
        done
    }

    async fn log_event(&self, account: AccountId, event: &str) -> StoreResult<()> {
        self.store.log_event(account, event).await
    }

    async fn events_of(&self, account: AccountId, limit: usize) -> StoreResult<Vec<String>> {
        self.store.events_of(account, limit).await
    }

    async fn names(&self, account: AccountId) -> StoreResult<AccountNames> {
        self.store.names(account).await
    }

    async fn profile_transfer_allowed(&self, account: AccountId) -> StoreResult<bool> {
        self.store.profile_transfer_allowed(account).await
    }

    async fn set_names(
        &self,
        account: AccountId,
        names: &AccountNames,
        main: Option<(ProfileId, String)>,
    ) -> StoreResult<()> {
        let writing = self.writing([Who::Account(account)]);
        let done = self.store.set_names(account, names, main).await;
        writing.ended();
        done
    }

    async fn delete_account(&self, account: AccountId) -> StoreResult<()> {
        let writing = self.writing([Who::Account(account)]);
        let done = self.store.delete_account(account).await;
        writing.ended();
        done
    }

    async fn move_profile(
        &self,
        from: AccountId,
        profile: ProfileId,
        to: AccountId,
        max: u32,
    ) -> StoreResult<()> {
        let writing = self.writing([Who::Account(from), Who::Account(to)]);
        let done = self.store.move_profile(from, profile, to, max).await;
        writing.ended();
        done
    }

    async fn insert_device_code(&self, row: &DeviceCodeRow) -> StoreResult<()> {
        self.store.insert_device_code(row).await
    }

    async fn device_code(&self, hash: &TokenHash) -> StoreResult<Option<DeviceCodeRow>> {
        self.store.device_code(hash).await
    }

    async fn device_code_by_user(&self, user_code: &str) -> StoreResult<Option<DeviceCodeRow>> {
        self.store.device_code_by_user(user_code).await
    }

    async fn note_device_poll(&self, hash: &TokenHash, at_ms: u64) -> StoreResult<()> {
        self.store.note_device_poll(hash, at_ms).await
    }

    async fn approve_device_code(&self, hash: &TokenHash, account: AccountId) -> StoreResult<bool> {
        self.store.approve_device_code(hash, account).await
    }

    async fn deny_device_code(&self, hash: &TokenHash) -> StoreResult<bool> {
        self.store.deny_device_code(hash).await
    }

    async fn delete_device_code(&self, hash: &TokenHash) -> StoreResult<bool> {
        self.store.delete_device_code(hash).await
    }

    async fn prune(
        &self,
        idle_before_ms: u64,
        events_before_ms: u64,
        now_ms: u64,
    ) -> StoreResult<u64> {
        let mut writing = WritingAll {
            epochs: &self.epochs,
            skip: false,
        };
        let done = self
            .store
            .prune(idle_before_ms, events_before_ms, now_ms)
            .await;
        if matches!(done, Ok(0)) {
            writing.skip = true;
        }
        done
    }

    async fn card(&self, session: SessionId) -> StoreResult<Option<serde_json::Value>> {
        self.store.card(session).await
    }

    async fn save_card(&self, seen: &DeviceCard<'_>) -> StoreResult<bool> {
        self.store.save_card(seen).await
    }
}
