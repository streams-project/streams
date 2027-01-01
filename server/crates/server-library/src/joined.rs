//! Position reports of many viewers, saved together. A player says where it is every half minute,
//! so these are nearly all the writes there are. While one transaction is on its way to the disk
//! the reports that arrive wait for it, and the next transaction takes all of them: the busier the
//! server, the less each report costs. A report alone waits for nothing.
//!
//! A report is answered after its transaction is on the disk, never before.

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use contract::command::Outcome;
use server_domain::{Clock, ProfileId};
use tokio::sync::oneshot;

use crate::positions::PositionAsk;
use crate::store::{LibraryError, LibraryStore, Row};

/// Most reports in one transaction.
const MOST: usize = 128;

/// Most reports allowed to wait behind the transaction in progress.
const WAITING_MAX: usize = 4096;

/// What reports are saved to.
#[async_trait]
pub(crate) trait Saves: Send + Sync + 'static {
    /// All of these or none. See [`LibraryStore::report`].
    async fn save(&self, asks: &[PositionAsk], now_ms: u64) -> Row<Vec<Outcome>>;
}

#[async_trait]
impl Saves for Arc<dyn LibraryStore> {
    async fn save(&self, asks: &[PositionAsk], now_ms: u64) -> Row<Vec<Outcome>> {
        let reported = self.report(asks, now_ms).await?;
        Ok(reported.into_iter().map(|one| one.outcome).collect())
    }
}

type Waiting = (PositionAsk, oneshot::Sender<Row<Outcome>>);

#[derive(Default)]
struct Line {
    waiting: VecDeque<Waiting>,
    /// Someone is saving, and will look at the line again.
    busy: bool,
}

/// The reports waiting for their transaction.
pub(crate) struct Joined<S = Arc<dyn LibraryStore>> {
    store: S,
    clock: Arc<dyn Clock>,
    line: Mutex<Line>,
}

/// Lets the next report start again if saving ended in any way but an empty line.
struct Turn<'a, S: Saves>(&'a Joined<S>);

impl<S: Saves> Drop for Turn<'_, S> {
    fn drop(&mut self) {
        self.0.with(|line| line.busy = false);
    }
}

impl<S: Saves> Joined<S> {
    pub fn new(store: S, clock: Arc<dyn Clock>) -> Self {
        Self {
            store,
            clock,
            line: Mutex::default(),
        }
    }

    fn with<T>(&self, change: impl FnOnce(&mut Line) -> T) -> T {
        change(&mut self.line.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Save one report, with whatever else is waiting. It is saved even when the caller stops
    /// waiting for the answer, which a retry with the same op id then gets.
    pub async fn report(self: &Arc<Self>, ask: PositionAsk) -> Row<Outcome> {
        let (tell, told) = oneshot::channel();
        let (accepted, starts) = self.with(|line| {
            let full = line.waiting.len() >= WAITING_MAX;
            if !full {
                line.waiting.push_back((ask, tell));
            }
            let starts = !line.waiting.is_empty() && !std::mem::replace(&mut line.busy, true);
            (!full, starts)
        });
        if starts {
            let joined = self.clone();
            tokio::spawn(async move { joined.save_all().await });
        }
        if !accepted {
            return Err(LibraryError::Unavailable);
        }
        told.await.unwrap_or(Err(LibraryError::Unavailable))
    }

    /// The next reports, at most one of a profile, since the second is judged by what the first
    /// wrote. None when the line is empty, and then the next report starts the saving again.
    fn next(&self) -> Option<Vec<Waiting>> {
        self.with(|line| {
            let mut taken: HashSet<ProfileId> = HashSet::new();
            let (mut group, mut later) = (Vec::new(), VecDeque::new());
            for one in line.waiting.drain(..) {
                if group.len() < MOST && taken.insert(one.0.profile) {
                    group.push(one);
                } else {
                    later.push_back(one);
                }
            }
            line.waiting = later;
            line.busy = !group.is_empty();
            line.busy.then_some(group)
        })
    }

    async fn save_all(&self) {
        while let Some(group) = self.next() {
            let turn = Turn(self);
            self.save(group).await;
            // the turn is not over: `next` decides that, with the line in its hands
            std::mem::forget(turn);
        }
    }

    async fn save(&self, group: Vec<Waiting>) {
        let (asks, tells): (Vec<_>, Vec<_>) = group.into_iter().unzip();
        let now = self.clock.now_ms();
        match self.store.save(&asks, now).await {
            Ok(outcomes) if outcomes.len() == asks.len() => {
                for (tell, outcome) in tells.into_iter().zip(outcomes) {
                    let _ = tell.send(Ok(outcome));
                }
            }
            // one report that cannot be saved, of a profile just deleted say, must not take the
            // others down with it
            _ if asks.len() > 1 => {
                for (tell, ask) in tells.into_iter().zip(asks) {
                    let alone = self.store.save(std::slice::from_ref(&ask), now).await;
                    let _ = tell.send(alone.and_then(only));
                }
            }
            failed => {
                for tell in tells {
                    let _ = tell.send(failed.clone().and_then(only));
                }
            }
        }
    }
}

fn only(outcomes: Vec<Outcome>) -> Row<Outcome> {
    match outcomes[..] {
        [outcome] => Ok(outcome),
        _ => Err(LibraryError::Unavailable),
    }
}

#[cfg(test)]
mod tests {
    use contract::{TitleKey, TitleKind};
    use server_domain::ManualClock;
    use tokio::sync::Semaphore;

    use super::*;

    /// Says which reports came together, waits for leave to save, and refuses one profile.
    struct Disk {
        leave: Semaphore,
        groups: Mutex<Vec<Vec<ProfileId>>>,
        gone: ProfileId,
    }

    #[async_trait]
    impl Saves for Arc<Disk> {
        async fn save(&self, asks: &[PositionAsk], _: u64) -> Row<Vec<Outcome>> {
            let group: Vec<ProfileId> = asks.iter().map(|ask| ask.profile).collect();
            self.groups.lock().unwrap().push(group.clone());
            self.leave.acquire().await.unwrap().forget();
            if group.contains(&self.gone) {
                return Err(LibraryError::Unavailable);
            }
            Ok(vec![Outcome::Applied; asks.len()])
        }
    }

    fn profile(number: u128) -> ProfileId {
        ProfileId(uuid::Uuid::from_u128(number))
    }

    fn ask(number: u128) -> PositionAsk {
        PositionAsk {
            profile: profile(number),
            op_id: number.to_string(),
            title: TitleKey::new(TitleKind::Movie, 1).unwrap(),
            episode: None,
            position_s: 60,
            duration_s: 600,
            watch_session_id: None,
            intent: None,
            base_version: None,
            at: 1,
            age_known: false,
        }
    }

    fn disk() -> (Arc<Disk>, Arc<Joined<Arc<Disk>>>) {
        let disk = Arc::new(Disk {
            leave: Semaphore::new(0),
            groups: Mutex::default(),
            gone: profile(99),
        });
        let clock = Arc::new(ManualClock::new(1_000));
        (disk.clone(), Arc::new(Joined::new(disk, clock)))
    }

    /// Reports sent one after the other, each on its own task.
    async fn send(
        joined: &Arc<Joined<Arc<Disk>>>,
        numbers: &[u128],
    ) -> Vec<tokio::task::JoinHandle<Row<Outcome>>> {
        let mut sent = Vec::new();
        for number in numbers {
            let (joined, ask) = (joined.clone(), ask(*number));
            sent.push(tokio::spawn(async move { joined.report(ask).await }));
            tokio::task::yield_now().await;
        }
        for _ in 0..8 {
            tokio::task::yield_now().await;
        }
        sent
    }

    #[tokio::test]
    async fn reports_that_wait_go_together_and_two_of_one_profile_do_not() {
        let (disk, joined) = disk();
        let sent = send(&joined, &[1, 2, 3, 2, 4]).await;
        assert!(sent.iter().all(|one| !one.is_finished()));
        disk.leave.add_permits(10);
        for one in sent {
            assert_eq!(one.await.unwrap(), Ok(Outcome::Applied));
        }
        let groups = disk.groups.lock().unwrap().clone();
        let numbered: Vec<Vec<ProfileId>> = [vec![1], vec![2, 3, 4], vec![2]]
            .iter()
            .map(|group| group.iter().copied().map(profile).collect())
            .collect();
        assert_eq!(groups, numbered);

        // The line is empty and still open.
        let sent = send(&joined, &[5]).await;
        for one in sent {
            assert_eq!(one.await.unwrap(), Ok(Outcome::Applied));
        }
    }

    #[tokio::test]
    async fn a_report_that_cannot_be_saved_takes_no_other_with_it() {
        let (disk, joined) = disk();
        let sent = send(&joined, &[1, 2, 99, 3]).await;
        disk.leave.add_permits(10);
        let mut answers = Vec::new();
        for one in sent {
            answers.push(one.await.unwrap().is_ok());
        }
        assert_eq!(answers, [true, true, false, true]);
    }

    #[tokio::test]
    async fn a_caller_that_stops_waiting_still_has_its_report_saved() {
        let (disk, joined) = disk();
        let sent = send(&joined, &[1, 2]).await;
        sent.iter().for_each(tokio::task::JoinHandle::abort);
        disk.leave.add_permits(10);
        for one in send(&joined, &[3]).await {
            assert_eq!(one.await.unwrap(), Ok(Outcome::Applied));
        }
        let groups = disk.groups.lock().unwrap().clone();
        assert!(groups.iter().flatten().any(|saved| *saved == profile(2)));
    }

    #[tokio::test]
    async fn a_stalled_line_refuses_new_reports_once_full_and_recovers_after_draining() {
        let (disk, joined) = disk();
        let first = send(&joined, &[0]).await;
        let mut queued = Vec::with_capacity(WAITING_MAX);
        for n in 100..(100 + WAITING_MAX as u128) {
            let (joined, ask) = (joined.clone(), ask(n));
            queued.push(tokio::spawn(async move { joined.report(ask).await }));
        }
        while joined.with(|line| line.waiting.len()) < WAITING_MAX {
            tokio::task::yield_now().await;
        }

        let overflow = tokio::time::timeout(
            std::time::Duration::from_millis(50),
            joined.report(ask(99_999)),
        )
        .await;
        assert_eq!(overflow, Ok(Err(LibraryError::Unavailable)));
        assert_eq!(joined.with(|line| line.waiting.len()), WAITING_MAX);

        disk.leave.add_permits(WAITING_MAX);
        for one in first.into_iter().chain(queued) {
            assert_eq!(one.await.unwrap(), Ok(Outcome::Applied));
        }
        assert_eq!(joined.report(ask(100_000)).await, Ok(Outcome::Applied));
    }
}
