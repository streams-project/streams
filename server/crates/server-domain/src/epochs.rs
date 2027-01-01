//! When a kept copy of a row may still be used. Every write moves the epoch of whoever it was
//! about, and a copy is good only while the epoch it was read under has not moved.
//!
//! The epochs sit in a fixed table, so nothing here grows with the number of people. Two people
//! can share a place in it. That costs one of them a read, and never gives either an old row.

use std::hash::{BuildHasher, Hash, RandomState};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

const PLACES: usize = 1 << 14;

/// How long a place stays shut after a write nobody saw the end of. The store may still finish it,
/// so nothing read in that time is kept.
const UNSURE: Duration = Duration::from_secs(60);

#[derive(Debug, Default)]
struct Place {
    epoch: AtomicU64,
    /// A reading of the table's clock. Zero is open.
    shut_until: AtomicU64,
}

/// The epochs of one kind of row.
#[derive(Debug)]
pub struct Epochs {
    hasher: RandomState,
    places: Box<[Place]>,
    /// Moves with every write, for a read that does not yet know whose row it will find.
    any: AtomicU64,
    /// Off while this server cannot hear what another one writes.
    listening: AtomicBool,
    /// Milliseconds on a clock that never goes back.
    ticks: fn() -> u64,
}

impl Epochs {
    /// `ticks` reads milliseconds off a clock that never goes back.
    #[must_use]
    pub fn new(ticks: fn() -> u64) -> Self {
        Self {
            hasher: RandomState::new(),
            places: (0..PLACES).map(|_| Place::default()).collect(),
            any: AtomicU64::new(1),
            listening: AtomicBool::new(true),
            ticks,
        }
    }

    fn place(&self, of: &impl Hash) -> &Place {
        let at = usize::try_from(self.hasher.hash_one(of) % PLACES as u64).unwrap_or(0);
        &self.places[at]
    }

    /// The epoch to read a row under, or none when nothing read now may be kept. Take it before
    /// the read: a write that lands in between then makes the copy stale and not the reader wrong.
    #[must_use]
    pub fn now_of(&self, of: &impl Hash) -> Option<u64> {
        let place = self.place(of);
        let shut = place.shut_until.load(Ordering::Acquire);
        let open = self.listening.load(Ordering::Acquire) && (shut == 0 || shut <= (self.ticks)());
        open.then(|| place.epoch.load(Ordering::Acquire))
    }

    /// Moves with every write to anyone.
    #[must_use]
    pub fn any(&self) -> u64 {
        self.any.load(Ordering::Acquire)
    }

    /// Something about this one was written. Answers with its new epoch. A copy read under the one
    /// before it may be brought up to date with what was written and used under this one: nothing
    /// else that this server knows of was written in between.
    pub fn wrote(&self, of: &impl Hash) -> u64 {
        // `any` first: whoever sees the new epoch of the place then also sees that `any` moved.
        self.any.fetch_add(1, Ordering::AcqRel);
        let before = self.place(of).epoch.fetch_add(1, Ordering::AcqRel);
        before.wrapping_add(1)
    }

    /// A write to this one began and its end was not seen.
    pub fn unsure(&self, of: &impl Hash) {
        let unsure = u64::try_from(UNSURE.as_millis()).unwrap_or(u64::MAX);
        let until = (self.ticks)().saturating_add(unsure);
        self.place(of).shut_until.fetch_max(until, Ordering::AcqRel);
        self.wrote(of);
    }

    /// Everything kept so far is stale.
    pub fn wrote_all(&self) {
        self.any.fetch_add(1, Ordering::AcqRel);
        for place in &self.places {
            place.epoch.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// Say whether the writes of other servers are heard. While they are not, nothing is kept, and
    /// what was kept before is stale once they are heard again.
    pub fn listen(&self, heard: bool) {
        if !heard {
            self.listening.store(false, Ordering::Release);
        }
        self.wrote_all();
        if heard {
            self.listening.store(true, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_makes_the_copies_of_one_person_stale() {
        let epochs = Epochs::new(|| 0);
        let (before, other) = (epochs.now_of(&1), epochs.now_of(&2));
        epochs.wrote(&1);
        assert_ne!(epochs.now_of(&1), before);
        // One in sixteen thousand times the two share a place, and then both are stale.
        assert!(epochs.now_of(&2) == other || epochs.now_of(&2) == epochs.now_of(&1));
    }

    #[test]
    fn a_write_whose_end_was_not_seen_keeps_nothing_for_a_minute() {
        static NOW: AtomicU64 = AtomicU64::new(5);
        let epochs = Epochs::new(|| NOW.load(Ordering::Relaxed));
        epochs.unsure(&1);
        assert_eq!(epochs.now_of(&1), None);
        NOW.store(60_004, Ordering::Relaxed);
        assert_eq!(epochs.now_of(&1), None);
        NOW.store(60_005, Ordering::Relaxed);
        assert!(epochs.now_of(&1).is_some());
    }

    #[test]
    fn nothing_is_kept_while_the_other_servers_are_not_heard() {
        let epochs = Epochs::new(|| 0);
        let before = epochs.now_of(&1);
        epochs.listen(false);
        assert_eq!(epochs.now_of(&1), None);
        epochs.listen(true);
        let after = epochs.now_of(&1);
        assert!(after.is_some() && after != before);
    }
}
