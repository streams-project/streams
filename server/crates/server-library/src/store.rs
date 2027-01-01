//! What the library needs from a database. Rows are read and written inside one transaction per
//! batch, with the profile's counter row locked, so a profile has one writer.

use async_trait::async_trait;
use contract::command::{Change, Outcome, SettingKey};
use contract::{EpisodeRef, TitleKey};
use server_domain::ProfileId;
use thiserror::Error;

use crate::model::{
    EpisodeProgress, EpisodeWatchSession, FeedRow, HiddenTitle, NotificationReadState,
    TitleReminder, TitleState,
};
use crate::positions::{PositionAsk, Reported};
use crate::reads::SettingsView;
use crate::taste::Taste;

/// Why a library call failed.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum LibraryError {
    /// The store did not answer. The op is not recorded, so a retry applies it.
    #[error("the store did not answer")]
    Unavailable,
    /// The batch is larger than a batch may be.
    #[error("too many ops in one batch")]
    BatchTooLarge,
}

/// Result of a library call.
pub type Row<T> = Result<T, LibraryError>;

/// One open transaction on one profile.
#[async_trait]
pub trait LibraryTx: Send {
    /// Whose library this writes.
    fn profile(&self) -> ProfileId;
    /// The next change number of this profile.
    async fn next_seq(&mut self) -> Row<u64>;
    /// The answer given to an op id already seen.
    async fn seen_op(&mut self, op_id: &str) -> Row<Option<Outcome>>;
    /// Keep the answer of an op.
    async fn record_op(&mut self, op_id: &str, outcome: Outcome, now_ms: u64) -> Row<()>;
    /// The row of a title.
    async fn title(&mut self, title: TitleKey) -> Row<Option<TitleState>>;
    /// Write the row of a title.
    async fn put_title(&mut self, row: &TitleState) -> Row<()>;
    /// The position of a title or episode.
    async fn progress(
        &mut self,
        title: TitleKey,
        episode: Option<EpisodeRef>,
    ) -> Row<Option<EpisodeProgress>>;
    /// Write a position.
    async fn put_progress(&mut self, row: &EpisodeProgress) -> Row<()>;
    /// Read one per-session watch history row.
    async fn watch_session(
        &mut self,
        title: TitleKey,
        episode: Option<EpisodeRef>,
        watch_session_id: &str,
    ) -> Row<Option<EpisodeWatchSession>>;
    /// Write or update one per-session watch history row.
    async fn put_watch_session(&mut self, row: &EpisodeWatchSession) -> Row<()>;
    /// The hidden fact of a title.
    async fn hidden(&mut self, title: TitleKey) -> Row<Option<HiddenTitle>>;
    /// Hide a title.
    async fn put_hidden(&mut self, row: &HiddenTitle) -> Row<()>;
    /// Remove a hidden fact.
    async fn drop_hidden(&mut self, title: TitleKey) -> Row<()>;
    /// Remove all positions and hidden facts changed at or before this time, in one operation.
    async fn clear_history(&mut self, at_ms: u64, seq: u64) -> Row<()>;
    /// When history was last cleared.
    async fn cleared_at(&mut self) -> Row<Option<u64>>;
    /// Change one setting. Answers false when a newer write already holds the field.
    async fn put_setting(
        &mut self,
        key: SettingKey,
        value: &str,
        at_ms: u64,
        seq: u64,
    ) -> Row<bool>;
    /// The taste row.
    async fn taste(&mut self) -> Row<Taste>;
    /// Write the taste row.
    async fn put_taste(&mut self, taste: &Taste) -> Row<()>;
    /// Keep a viewing signal.
    async fn add_feed(&mut self, row: FeedRow) -> Row<()>;
    /// Keep a refused trailer.
    async fn add_refused_trailer(&mut self, title: TitleKey, at_ms: u64) -> Row<()>;
    /// Read reminder on a title.
    async fn reminder(&mut self, title: TitleKey) -> Row<Option<TitleReminder>>;
    /// Write reminder on a title.
    async fn put_reminder(&mut self, row: &TitleReminder) -> Row<()>;
    /// Add the selected feed item IDs to the profile's read marks.
    async fn mark_notifications_read(&mut self, ids: &[String]) -> Row<()>;
    /// End the transaction.
    async fn commit(self: Box<Self>) -> Row<()>;
}

/// Reads of a profile's library. These answer keys; titles leave only through the rules.
#[async_trait]
pub trait LibraryRead: Send + Sync {
    /// Titles on the list, newest first.
    async fn list(&self, profile: ProfileId, limit: usize) -> Row<Vec<TitleKey>>;
    /// Titles rated up or love, and titles rated down, newest first.
    async fn rated(
        &self,
        profile: ProfileId,
        limit: usize,
    ) -> Row<Vec<(TitleKey, contract::Rating)>>;
    /// Whether a title is on the list, and how it is rated.
    async fn standing(
        &self,
        profile: ProfileId,
        title: TitleKey,
    ) -> Row<(bool, Option<contract::Rating>)>;
    /// The newest positions. Hidden titles are left out, and so is a position in a series that
    /// names no episode, as old versions kept them: see [`EpisodeProgress::is_placed`].
    async fn recent(&self, profile: ProfileId, limit: usize) -> Row<Vec<EpisodeProgress>>;
    /// Every position of one title that `recent` would hold, newest first, as they are in the store
    /// at one moment. Never answered from what is kept: a write another server made counts.
    async fn places_of(&self, profile: ProfileId, title: TitleKey) -> Row<Vec<EpisodeProgress>>;
    /// The same, from what is kept where that holds them all. For a page, which is read far more
    /// often than played.
    async fn kept_places_of(
        &self,
        profile: ProfileId,
        title: TitleKey,
    ) -> Row<Vec<EpisodeProgress>> {
        self.places_of(profile, title).await
    }
    /// Every saved position, newest first, hidden titles included. `recent` is what rows are
    /// built from; this is what a person is owed when they ask for their viewing activity, which
    /// must not stop at the titles they hid.
    async fn positions(&self, profile: ProfileId, limit: usize) -> Row<Vec<EpisodeProgress>>;
    /// The titles hidden from this profile's rows, newest first.
    async fn hidden_titles(&self, profile: ProfileId, limit: usize) -> Row<Vec<HiddenTitle>>;
    /// The saved position of a title or episode.
    async fn position(
        &self,
        profile: ProfileId,
        title: TitleKey,
        episode: Option<EpisodeRef>,
    ) -> Row<Option<EpisodeProgress>>;
    /// All non-destructive per-session watch history rows for a title or episode.
    async fn watch_sessions(
        &self,
        profile: ProfileId,
        title: TitleKey,
        episode: Option<EpisodeRef>,
    ) -> Row<Vec<EpisodeWatchSession>>;
    /// Taste of a profile.
    async fn taste_of(&self, profile: ProfileId) -> Row<Taste>;
    /// Titles this profile started or finished, for removing from rows.
    async fn seen(&self, profile: ProfileId, limit: usize) -> Row<Vec<TitleKey>>;
    /// Settings of a profile.
    async fn settings(&self, profile: ProfileId) -> Row<SettingsView>;
    /// The last change number given out.
    async fn latest(&self, profile: ProfileId) -> Row<u64>;
    /// Changes after a change number, oldest first, at most `limit`. The cursor is the last seq.
    async fn changes_after(
        &self,
        profile: ProfileId,
        after: u64,
        limit: usize,
    ) -> Row<(Vec<Change>, u64)>;
    /// Remove every taste row and viewing signal of this profile, on consent withdrawal.
    async fn forget_taste(&self, profile: ProfileId) -> Row<()>;
    /// Delete old viewing signals.
    async fn prune_feed(&self, before_ms: u64) -> Row<u64>;
    /// Reminders of a profile, newest first.
    async fn reminders(&self, profile: ProfileId, limit: usize) -> Row<Vec<TitleKey>>;
    /// Check if a title has a reminder set.
    async fn is_reminded(&self, profile: ProfileId, title: TitleKey) -> Row<bool>;
    /// Read marks for notifications of a profile.
    async fn notification_reads(&self, profile: ProfileId) -> Row<NotificationReadState>;
    /// A number that moves whenever anything of this profile's library is written, so what was made
    /// from it can be used again. None when this store cannot tell.
    fn stamp(&self, _profile: ProfileId) -> Option<u64> {
        None
    }
}

/// A whole library store.
#[async_trait]
pub trait LibraryStore: LibraryRead {
    /// Open the writer of one profile. A second writer waits.
    async fn begin(&self, profile: ProfileId) -> Row<Box<dyn LibraryTx>>;
    /// Save one position report of each of these profiles, all of them or none, and answer with
    /// what became of them in order. An op id seen before gets its old answer. No profile is named
    /// twice.
    ///
    /// # Errors
    /// The store did not answer, or refused one of them. None is kept then.
    async fn report(&self, asks: &[PositionAsk], now_ms: u64) -> Row<Vec<Reported>>;
    /// Remove everything this store holds for a profile: its list and ratings, its positions and
    /// hidden titles, its settings, its taste and viewing signals, its reminders, its read marks,
    /// its refused trailers, its op ids and its change counter.
    ///
    /// On Postgres the foreign keys already carry these rows away with the profile row, so this
    /// is the same answer by another route and running both changes nothing. It exists because a
    /// store that cannot be asked to do it cannot be proved to do it: the memory store is the one
    /// CI runs, and nothing in it models the cascade. Deletion calls this for every profile it
    /// removes, so "deleting a profile removes its library" is a rule both stores answer.
    ///
    /// # Errors
    /// The store did not answer. The profile's rows may then be partly removed.
    async fn delete_profile(&self, profile: ProfileId) -> Row<()>;
}
