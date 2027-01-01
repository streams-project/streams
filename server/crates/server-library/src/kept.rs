//! A library that remembers what it read. A profile's lists, history, taste, settings and
//! reminders are read again only after something wrote to that part of them, so most requests of a
//! signed-in viewer ask the database nothing.
//!
//! What was read is never served after a write this server made or heard of: see [`Epochs`]. Only a
//! position report, which is nearly every write there is, does not make the history be read again:
//! see [`History::after`].

use std::iter::repeat;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use contract::command::{Change, Outcome, SettingKey};
use contract::{EpisodeRef, Rating, TitleKey, TitleKind};
use moka::sync::Cache;
use server_domain::ProfileId;
use server_domain::epochs::Epochs;

use crate::model::{
    EpisodeProgress, EpisodeWatchSession, FeedRow, HiddenTitle, NotificationReadState,
    TitleReminder, TitleState,
};
use crate::positions::{PositionAsk, Reported};
use crate::reads::SettingsView;
use crate::store::{LibraryRead, LibraryStore, LibraryTx, Row};
use crate::taste::Taste;

/// Most rows kept of one list of one profile. A question that needs more goes to the store.
const KEPT_ROWS: usize = 500;
/// Every row is read again after this long at the latest, for a change made by hand in the database.
const KEPT_AT_MOST: Duration = Duration::from_secs(5 * 60);

/// The parts of a library that change apart from each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Part {
    Titles,
    History,
    Taste,
    Settings,
    Reminders,
    Reads,
    /// Moves with every other part.
    Any,
}

const PARTS: [Part; 6] = [
    Part::Titles,
    Part::History,
    Part::Taste,
    Part::Settings,
    Part::Reminders,
    Part::Reads,
];

/// One list as it was read. It is `whole` when the store held no more rows than were asked for.
#[derive(Debug)]
struct List<T> {
    rows: Box<[T]>,
    whole: bool,
}

impl<T: Clone> List<T> {
    fn of(rows: Vec<T>) -> Self {
        Self {
            whole: rows.len() < KEPT_ROWS,
            rows: rows.into(),
        }
    }

    fn first(&self, limit: usize) -> Vec<T> {
        self.rows.iter().take(limit).cloned().collect()
    }
}

/// What was watched, as a whole read of the store gave it or as reports have moved it since.
#[derive(Debug)]
struct History {
    list: List<EpisodeProgress>,
    /// The change number of the last write it is known to hold. Every write to a history takes the
    /// next one.
    seq: u64,
    /// When the store was read, in ticks. A report does not make it younger.
    read_ms: u64,
}

impl History {
    /// This history after a report moved one point of it, or none when anything else was or may
    /// have been written in between, on whatever server.
    fn after(&self, point: &EpisodeProgress) -> Option<Self> {
        let age = |row: &EpisodeProgress| (row.changed_ms, row.seq);
        if point.seq != self.seq + 1 || self.list.rows.iter().any(|row| row.seq > point.seq) {
            return None;
        }
        let mut rows = Vec::with_capacity(self.list.rows.len() + 1);
        let other =
            |row: &&EpisodeProgress| row.title != point.title || row.episode != point.episode;
        rows.extend(self.list.rows.iter().filter(other).cloned());
        let at = rows.partition_point(|row| age(row) > age(point));
        rows.insert(at, point.clone());
        // Past the kept rows the store may hold more, and a point never moves down.
        let whole = self.list.whole && rows.len() < KEPT_ROWS;
        rows.truncate(KEPT_ROWS);
        Some(Self {
            list: List {
                rows: rows.into(),
                whole,
            },
            seq: point.seq,
            read_ms: self.read_ms,
        })
    }

    fn is_old(&self, now_ms: u64) -> bool {
        u128::from(now_ms.saturating_sub(self.read_ms)) >= KEPT_AT_MOST.as_millis()
    }
}

/// Values of one part, each beside the epoch it was read under.
type Kept<T> = Cache<ProfileId, (u64, Arc<T>)>;

fn kept<T: Send + Sync + 'static>(bytes: u64, weigh: fn(&T) -> usize) -> Kept<T> {
    /// What the cache itself spends on an entry.
    const ENTRY: usize = 256;
    Cache::builder()
        .max_capacity(bytes)
        .weigher(move |_, (_, value): &(u64, Arc<T>)| {
            u32::try_from(ENTRY + weigh(value)).unwrap_or(u32::MAX)
        })
        .time_to_live(KEPT_AT_MOST)
        .build()
}

fn weigh_rows<T>(list: &List<T>) -> usize {
    list.rows.len() * size_of::<T>()
}

/// A store in front of another, answering from memory what has not changed.
pub struct KeptLibrary {
    store: Arc<dyn LibraryStore>,
    epochs: Arc<Epochs>,
    list: Kept<List<TitleKey>>,
    rated: Kept<List<(TitleKey, Rating)>>,
    recent: Kept<History>,
    reminders: Kept<List<TitleKey>>,
    taste: Kept<Taste>,
    settings: Kept<SettingsView>,
    reads: Kept<NotificationReadState>,
    latest: Kept<u64>,
    /// The clock the age of a history is read off.
    ticks: fn() -> u64,
}

impl std::fmt::Debug for KeptLibrary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeptLibrary")
    }
}

impl KeptLibrary {
    /// Keep at most about `bytes` of what this store answers.
    #[must_use]
    pub fn new(store: Arc<dyn LibraryStore>, bytes: u64) -> Self {
        let share = |parts: u64| bytes / 17 * parts;
        Self {
            store,
            epochs: Arc::new(Epochs::new(server_accounts::ticks)),
            list: kept(share(2), weigh_rows),
            rated: kept(share(2), weigh_rows),
            recent: kept(share(7), |history| weigh_rows(&history.list)),
            reminders: kept(share(1), weigh_rows),
            taste: kept(share(2), |taste| taste.weights.len() * 64),
            settings: kept(share(1), |_| size_of::<SettingsView>() + 128),
            reads: kept(share(1), |state| {
                state.dismissed.iter().map(|id| id.len() + 24).sum()
            }),
            latest: kept(share(1), |_| 0),
            ticks: server_accounts::ticks,
        }
    }

    /// Something outside this store wrote to this profile's library.
    pub fn wrote(&self, profile: ProfileId) {
        for part in PARTS {
            self.epochs.wrote(&(profile, part));
        }
        self.epochs.wrote(&(profile, Part::Any));
    }

    /// Say whether writes made elsewhere reach [`KeptLibrary::wrote`]. While they do not, every
    /// question goes to the store.
    pub fn listen(&self, heard: bool) {
        self.epochs.listen(heard);
    }

    async fn history(&self, profile: ProfileId) -> Row<Arc<History>> {
        let load = async {
            let read_ms = (self.ticks)();
            // The number before the rows: a write between the two makes this look older than it
            // is, and then a report after it reads everything again.
            let seq = self.latest(profile).await?;
            let rows = self.store.recent(profile, KEPT_ROWS).await?;
            Ok(History {
                list: List::of(rows),
                seq,
                read_ms,
            })
        };
        let kept = self.recent.get(&profile);
        if kept.is_some_and(|(_, history)| history.is_old((self.ticks)())) {
            self.recent.invalidate(&profile);
        }
        self.read(&self.recent, (profile, Part::History), load)
            .await
    }

    /// A report is on the disk and moved this point.
    fn moved(&self, writing: Writing, point: &EpisodeProgress) {
        let profile = writing.profile;
        let (history, any) = writing.ended_in();
        // Kept under the epoch just before this write, so not under one that another write ended.
        if let Some((under, kept)) = self.recent.get(&profile)
            && under.wrapping_add(1) == history
            && let Some(kept) = kept.after(point)
        {
            self.recent.insert(profile, (history, Arc::new(kept)));
        }
        if let Some((under, latest)) = self.latest.get(&profile)
            && under.wrapping_add(1) == any
            && *latest + 1 == point.seq
        {
            self.latest.insert(profile, (any, Arc::new(point.seq)));
        }
    }

    async fn read<T: Send + Sync + 'static>(
        &self,
        cache: &Kept<T>,
        of: (ProfileId, Part),
        load: impl Future<Output = Row<T>> + Send,
    ) -> Row<Arc<T>> {
        let epoch = self.epochs.now_of(&of);
        if let Some(epoch) = epoch
            && let Some((read_under, value)) = cache.get(&of.0)
            && read_under == epoch
        {
            return Ok(value);
        }
        let value = Arc::new(load.await?);
        if let Some(epoch) = epoch {
            cache.insert(of.0, (epoch, value.clone()));
        }
        Ok(value)
    }
}

#[async_trait]
impl LibraryRead for KeptLibrary {
    async fn list(&self, profile: ProfileId, limit: usize) -> Row<Vec<TitleKey>> {
        if limit > KEPT_ROWS {
            return self.store.list(profile, limit).await;
        }
        let load = async { self.store.list(profile, KEPT_ROWS).await.map(List::of) };
        let list = self.read(&self.list, (profile, Part::Titles), load);
        Ok(list.await?.first(limit))
    }

    async fn rated(&self, profile: ProfileId, limit: usize) -> Row<Vec<(TitleKey, Rating)>> {
        if limit > KEPT_ROWS {
            return self.store.rated(profile, limit).await;
        }
        let load = async { self.store.rated(profile, KEPT_ROWS).await.map(List::of) };
        let list = self.read(&self.rated, (profile, Part::Titles), load);
        Ok(list.await?.first(limit))
    }

    async fn standing(&self, profile: ProfileId, title: TitleKey) -> Row<(bool, Option<Rating>)> {
        let of = (profile, Part::Titles);
        let load = async { self.store.list(profile, KEPT_ROWS).await.map(List::of) };
        let saved = self.read(&self.list, of, load).await?;
        let load = async { self.store.rated(profile, KEPT_ROWS).await.map(List::of) };
        let rated = self.read(&self.rated, of, load).await?;
        let in_list = saved.rows.contains(&title);
        let rating = rated.rows.iter().find(|(key, _)| *key == title);
        if (in_list || saved.whole) && (rating.is_some() || rated.whole) {
            return Ok((in_list, rating.map(|(_, rating)| *rating)));
        }
        self.store.standing(profile, title).await
    }

    async fn recent(&self, profile: ProfileId, limit: usize) -> Row<Vec<EpisodeProgress>> {
        if limit > KEPT_ROWS {
            return self.store.recent(profile, limit).await;
        }
        Ok(self.history(profile).await?.list.first(limit))
    }

    async fn places_of(&self, profile: ProfileId, title: TitleKey) -> Row<Vec<EpisodeProgress>> {
        self.store.places_of(profile, title).await
    }

    async fn kept_places_of(
        &self,
        profile: ProfileId,
        title: TitleKey,
    ) -> Row<Vec<EpisodeProgress>> {
        let history = self.history(profile).await?;
        let rows = history.list.rows.iter();
        let found: Vec<_> = rows.filter(|row| row.title == title).cloned().collect();
        // Past the kept rows there may be older places of a series. A film has only one.
        let all = history.list.whole || (title.kind() == TitleKind::Movie && !found.is_empty());
        if all {
            return Ok(found);
        }
        self.store.places_of(profile, title).await
    }

    async fn positions(&self, profile: ProfileId, limit: usize) -> Row<Vec<EpisodeProgress>> {
        self.store.positions(profile, limit).await
    }

    async fn hidden_titles(&self, profile: ProfileId, limit: usize) -> Row<Vec<HiddenTitle>> {
        self.store.hidden_titles(profile, limit).await
    }

    async fn position(
        &self,
        profile: ProfileId,
        title: TitleKey,
        episode: Option<EpisodeRef>,
    ) -> Row<Option<EpisodeProgress>> {
        self.store.position(profile, title, episode).await
    }

    async fn watch_sessions(
        &self,
        profile: ProfileId,
        title: TitleKey,
        episode: Option<EpisodeRef>,
    ) -> Row<Vec<EpisodeWatchSession>> {
        self.store.watch_sessions(profile, title, episode).await
    }

    async fn taste_of(&self, profile: ProfileId) -> Row<Taste> {
        let load = self.store.taste_of(profile);
        let taste = self.read(&self.taste, (profile, Part::Taste), load).await?;
        Ok(Taste::clone(&taste))
    }

    async fn seen(&self, profile: ProfileId, limit: usize) -> Row<Vec<TitleKey>> {
        if limit > KEPT_ROWS {
            return self.store.seen(profile, limit).await;
        }
        let history = self.history(profile).await?;
        let rows = history.list.rows.iter();
        Ok(rows.take(limit).map(|row| row.title).collect())
    }

    async fn settings(&self, profile: ProfileId) -> Row<SettingsView> {
        let load = self.store.settings(profile);
        let settings = self.read(&self.settings, (profile, Part::Settings), load);
        Ok(SettingsView::clone(&*settings.await?))
    }

    async fn latest(&self, profile: ProfileId) -> Row<u64> {
        let load = self.store.latest(profile);
        Ok(*self.read(&self.latest, (profile, Part::Any), load).await?)
    }

    async fn changes_after(
        &self,
        profile: ProfileId,
        after: u64,
        limit: usize,
    ) -> Row<(Vec<Change>, u64)> {
        // Most devices ask when nothing happened.
        if after > 0 && after >= self.latest(profile).await? {
            return Ok((Vec::new(), after));
        }
        self.store.changes_after(profile, after, limit).await
    }

    async fn forget_taste(&self, profile: ProfileId) -> Row<()> {
        let writing = self.writing(profile, &[Part::Taste]);
        let done = self.store.forget_taste(profile).await;
        writing.ended();
        done
    }

    async fn prune_feed(&self, before_ms: u64) -> Row<u64> {
        self.store.prune_feed(before_ms).await
    }

    async fn reminders(&self, profile: ProfileId, limit: usize) -> Row<Vec<TitleKey>> {
        if limit > KEPT_ROWS {
            return self.store.reminders(profile, limit).await;
        }
        let load = async { self.store.reminders(profile, KEPT_ROWS).await.map(List::of) };
        let list = self.read(&self.reminders, (profile, Part::Reminders), load);
        Ok(list.await?.first(limit))
    }

    async fn is_reminded(&self, profile: ProfileId, title: TitleKey) -> Row<bool> {
        let load = async { self.store.reminders(profile, KEPT_ROWS).await.map(List::of) };
        let list = self
            .read(&self.reminders, (profile, Part::Reminders), load)
            .await?;
        if list.whole || list.rows.contains(&title) {
            return Ok(list.rows.contains(&title));
        }
        self.store.is_reminded(profile, title).await
    }

    async fn notification_reads(&self, profile: ProfileId) -> Row<NotificationReadState> {
        let load = self.store.notification_reads(profile);
        let reads = self.read(&self.reads, (profile, Part::Reads), load).await?;
        Ok(NotificationReadState::clone(&reads))
    }

    fn stamp(&self, profile: ProfileId) -> Option<u64> {
        self.epochs.now_of(&(profile, Part::Any))
    }
}

#[async_trait]
impl LibraryStore for KeptLibrary {
    async fn begin(&self, profile: ProfileId) -> Row<Box<dyn LibraryTx>> {
        let tx = self.store.begin(profile).await?;
        Ok(Box::new(KeptTx {
            tx,
            writing: self.writing(profile, &[]),
        }))
    }

    async fn report(&self, asks: &[PositionAsk], now_ms: u64) -> Row<Vec<Reported>> {
        let writing: Vec<Writing> = asks
            .iter()
            .map(|ask| self.writing(ask.profile, &[Part::History]))
            .collect();
        let done = self.store.report(asks, now_ms).await;
        let reported = done.iter().flatten().map(|one| one.point.as_ref());
        for (writing, point) in writing.into_iter().zip(reported.chain(repeat(None))) {
            match point {
                Some(point) => self.moved(writing, point),
                None => writing.ended(),
            }
        }
        done
    }

    async fn delete_profile(&self, profile: ProfileId) -> Row<()> {
        let writing = self.writing(profile, &PARTS);
        let done = self.store.delete_profile(profile).await;
        writing.ended();
        done
    }
}

impl KeptLibrary {
    fn writing(&self, profile: ProfileId, parts: &[Part]) -> Writing {
        let mut writing = Writing {
            epochs: self.epochs.clone(),
            profile,
            parts: [false; PARTS.len()],
            any: false,
            ended: false,
        };
        for part in parts {
            writing.touch(*part);
        }
        writing
    }
}

/// The parts one write touched. Whatever way the write ends, their epochs move.
struct Writing {
    epochs: Arc<Epochs>,
    profile: ProfileId,
    parts: [bool; PARTS.len()],
    /// It wrote something, if only the next change number.
    any: bool,
    ended: bool,
}

impl Writing {
    fn touch(&mut self, part: Part) {
        self.any = true;
        for (at, one) in PARTS.iter().enumerate() {
            self.parts[at] |= *one == part;
        }
    }

    /// A report ended. Answers with the epochs of the history and of the whole library that it
    /// made.
    fn ended_in(mut self) -> (u64, u64) {
        (self.parts, self.any) = ([false; PARTS.len()], false);
        let wrote = |part| self.epochs.wrote(&(self.profile, part));
        (wrote(Part::History), wrote(Part::Any))
    }

    /// The store answered, for good or ill.
    fn ended(mut self) {
        self.ended = true;
    }
}

impl Drop for Writing {
    /// A write that is dropped before it ended may still land, as when a request passes its
    /// deadline while the store commits. Its parts are then not kept for a while.
    fn drop(&mut self) {
        let parts = PARTS.into_iter().zip(self.parts);
        for (part, _) in parts
            .chain([(Part::Any, self.any)])
            .filter(|(_, touched)| *touched)
        {
            if self.ended {
                self.epochs.wrote(&(self.profile, part));
            } else {
                self.epochs.unsure(&(self.profile, part));
            }
        }
    }
}

/// A transaction that notes what it writes.
struct KeptTx {
    tx: Box<dyn LibraryTx>,
    writing: Writing,
}

#[async_trait]
impl LibraryTx for KeptTx {
    fn profile(&self) -> ProfileId {
        self.tx.profile()
    }

    async fn next_seq(&mut self) -> Row<u64> {
        self.writing.any = true;
        self.tx.next_seq().await
    }

    async fn seen_op(&mut self, op_id: &str) -> Row<Option<Outcome>> {
        self.tx.seen_op(op_id).await
    }

    async fn record_op(&mut self, op_id: &str, outcome: Outcome, now_ms: u64) -> Row<()> {
        self.tx.record_op(op_id, outcome, now_ms).await
    }

    async fn title(&mut self, title: TitleKey) -> Row<Option<TitleState>> {
        self.tx.title(title).await
    }

    async fn put_title(&mut self, row: &TitleState) -> Row<()> {
        self.writing.touch(Part::Titles);
        self.tx.put_title(row).await
    }

    async fn progress(
        &mut self,
        title: TitleKey,
        episode: Option<EpisodeRef>,
    ) -> Row<Option<EpisodeProgress>> {
        self.tx.progress(title, episode).await
    }

    async fn put_progress(&mut self, row: &EpisodeProgress) -> Row<()> {
        self.writing.touch(Part::History);
        self.tx.put_progress(row).await
    }

    async fn watch_session(
        &mut self,
        title: TitleKey,
        episode: Option<EpisodeRef>,
        watch_session_id: &str,
    ) -> Row<Option<EpisodeWatchSession>> {
        self.tx
            .watch_session(title, episode, watch_session_id)
            .await
    }

    async fn put_watch_session(&mut self, row: &EpisodeWatchSession) -> Row<()> {
        self.tx.put_watch_session(row).await
    }

    async fn hidden(&mut self, title: TitleKey) -> Row<Option<HiddenTitle>> {
        self.tx.hidden(title).await
    }

    async fn put_hidden(&mut self, row: &HiddenTitle) -> Row<()> {
        self.writing.touch(Part::History);
        self.tx.put_hidden(row).await
    }

    async fn drop_hidden(&mut self, title: TitleKey) -> Row<()> {
        self.writing.touch(Part::History);
        self.tx.drop_hidden(title).await
    }

    async fn clear_history(&mut self, at_ms: u64, seq: u64) -> Row<()> {
        self.writing.touch(Part::History);
        self.tx.clear_history(at_ms, seq).await
    }

    async fn cleared_at(&mut self) -> Row<Option<u64>> {
        self.tx.cleared_at().await
    }

    async fn put_setting(
        &mut self,
        key: SettingKey,
        value: &str,
        at_ms: u64,
        seq: u64,
    ) -> Row<bool> {
        self.writing.touch(Part::Settings);
        self.tx.put_setting(key, value, at_ms, seq).await
    }

    async fn taste(&mut self) -> Row<Taste> {
        self.tx.taste().await
    }

    async fn put_taste(&mut self, taste: &Taste) -> Row<()> {
        self.writing.touch(Part::Taste);
        self.tx.put_taste(taste).await
    }

    async fn add_feed(&mut self, row: FeedRow) -> Row<()> {
        self.tx.add_feed(row).await
    }

    async fn add_refused_trailer(&mut self, title: TitleKey, at_ms: u64) -> Row<()> {
        self.tx.add_refused_trailer(title, at_ms).await
    }

    async fn reminder(&mut self, title: TitleKey) -> Row<Option<TitleReminder>> {
        self.tx.reminder(title).await
    }

    async fn put_reminder(&mut self, row: &TitleReminder) -> Row<()> {
        self.writing.touch(Part::Reminders);
        self.tx.put_reminder(row).await
    }

    async fn mark_notifications_read(&mut self, ids: &[String]) -> Row<()> {
        self.writing.touch(Part::Reads);
        self.tx.mark_notifications_read(ids).await
    }

    async fn commit(self: Box<Self>) -> Row<()> {
        let Self { tx, writing } = *self;
        let done = tx.commit().await;
        writing.ended();
        done
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    fn point(film: u32, changed_ms: u64, seq: u64) -> EpisodeProgress {
        EpisodeProgress {
            title: TitleKey::new(TitleKind::Movie, film).unwrap(),
            episode: None,
            position_s: 60,
            duration_s: 600,
            completed: false,
            version: 1,
            changed_ms,
            seq,
            active_session_id: None,
            restart_epoch: 0,
        }
    }

    /// Films 1 to `films`, the last one watched last.
    fn history(films: u32) -> History {
        let rows = (1..=films).rev();
        let rows = rows.map(|film| point(film, u64::from(film) * 10, u64::from(film)));
        History {
            list: List::of(rows.take(KEPT_ROWS).collect()),
            seq: u64::from(films),
            read_ms: 1000,
        }
    }

    fn films(history: &History) -> Vec<u32> {
        history.list.rows.iter().map(|row| row.title.id()).collect()
    }

    #[test]
    fn a_point_moves_to_its_place_by_time() {
        let before = history(3);
        assert_eq!(films(&before.after(&point(1, 40, 4)).unwrap()), [1, 3, 2]);
        assert_eq!(
            films(&before.after(&point(9, 25, 4)).unwrap()),
            [3, 9, 2, 1]
        );
        // The later write of two at the same time comes first, as the store orders them.
        let after = before.after(&point(1, 30, 4)).unwrap();
        assert_eq!((films(&after), after.seq), (vec![1, 3, 2], 4));
    }

    #[test]
    fn a_write_that_was_not_seen_is_not_guessed_at() {
        let before = history(3);
        assert!(before.after(&point(1, 40, 3)).is_none());
        assert!(before.after(&point(1, 40, 5)).is_none());
        // Read after another write landed and before this server heard of it.
        let newer = History {
            seq: 2,
            ..history(4)
        };
        assert!(newer.after(&point(1, 50, 3)).is_none());
    }

    #[test]
    fn the_kept_rows_stay_the_newest_ones() {
        let most = u32::try_from(KEPT_ROWS).unwrap();
        let full = history(most - 1)
            .after(&point(9999, 1, u64::from(most)))
            .unwrap();
        assert_eq!((full.list.rows.len(), full.list.whole), (KEPT_ROWS, false));
        let next = u64::from(most) + 1;
        let moved = full.after(&point(7777, 9_000_000, next)).unwrap();
        assert_eq!(
            (moved.list.rows.len(), moved.list.whole),
            (KEPT_ROWS, false)
        );
        assert_eq!(films(&moved)[..2], [7777, most - 1]);
        assert!(!films(&moved).contains(&9999));
    }

    #[test]
    fn a_report_makes_no_history_younger() {
        let after = history(3).after(&point(1, 40, 4)).unwrap();
        let most = u64::try_from(KEPT_AT_MOST.as_millis()).unwrap();
        assert!(!after.is_old(1000 + most - 1));
        assert!(after.is_old(1000 + most));
    }

    /// Somebody mends a row by hand in the database, which takes no change number and is heard by
    /// nobody. It is seen after five minutes, however often the player reports.
    #[tokio::test]
    async fn a_row_changed_by_hand_is_seen_though_reports_keep_coming() {
        static NOW: AtomicU64 = AtomicU64::new(1000);
        const MINUTE: u64 = 60_000;
        let store = Arc::new(crate::MemoryLibrary::default());
        let mut kept = KeptLibrary::new(Arc::new(store.clone()), 1 << 20);
        kept.ticks = || NOW.load(Ordering::Relaxed);
        let profile = ProfileId(uuid::Uuid::from_u128(1));
        let report = async |film: u32, minute: u64| {
            let ask = PositionAsk {
                profile,
                op_id: format!("{film}-{minute}"),
                title: TitleKey::new(TitleKind::Movie, film).unwrap(),
                episode: None,
                position_s: 60 + u32::try_from(minute).unwrap(),
                duration_s: 6000,
                watch_session_id: None,
                intent: None,
                base_version: None,
                at: minute * MINUTE,
                age_known: true,
            };
            kept.report(&[ask], minute * MINUTE).await.unwrap();
        };
        let mended = async || {
            let rows = kept.recent(profile, 10).await.unwrap();
            let row = rows.into_iter().find(|row| row.title.id() == 1).unwrap();
            row.position_s
        };
        report(1, 1).await;
        assert_eq!(mended().await, 61);
        let mut tx = store.begin(profile).await.unwrap();
        let mut row = store.recent(profile, 10).await.unwrap().remove(0);
        row.position_s = 4000;
        tx.put_progress(&row).await.unwrap();
        tx.commit().await.unwrap();

        for minute in 2..=5 {
            NOW.fetch_add(MINUTE, Ordering::Relaxed);
            report(2, minute).await;
            assert_eq!(mended().await, 61, "kept, and {minute} is too early");
        }
        NOW.fetch_add(MINUTE, Ordering::Relaxed);
        report(2, 6).await;
        assert_eq!(mended().await, 4000);
    }
}
