//! Bounded TTL cache for completed searches.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use contract::finder::{FindAnswer, FindOutcome};

use crate::search::RunKey;

struct CacheEntry {
    answer: FindAnswer,
    stored_at: Instant,
    expires_at: Instant,
}

/// Process-local TTL cache for finished search answers.
pub(crate) struct SearchCache {
    ttl: Duration,
    negative_ttl: Duration,
    max_entries: usize,
    entries: Mutex<HashMap<RunKey, CacheEntry>>,
}

impl SearchCache {
    pub(crate) fn new(ttl: Duration, negative_ttl: Duration, max_entries: usize) -> Self {
        Self {
            ttl,
            negative_ttl,
            max_entries,
            entries: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) fn get(&self, key: &RunKey) -> Option<FindAnswer> {
        if self.max_entries == 0 || (self.ttl.is_zero() && self.negative_ttl.is_zero()) {
            return None;
        }
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        if let Some(entry) = entries.get(key) {
            if entry.expires_at > now {
                return Some(entry.answer.clone());
            }
            entries.remove(key);
        }
        None
    }

    pub(crate) fn put(&self, key: RunKey, mut answer: FindAnswer) {
        if self.max_entries == 0 {
            return;
        }
        let ttl = match answer.outcome {
            FindOutcome::Found => self.ttl,
            FindOutcome::NotFound => self.negative_ttl,
            _ => return,
        };
        if ttl.is_zero() {
            return;
        }
        // Cached answers are complete snapshots and carry no live job handle.
        answer.job = None;
        let now = Instant::now();
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if entries.len() >= self.max_entries && !entries.contains_key(&key) {
            entries.retain(|_, entry| entry.expires_at > now);
            while entries.len() >= self.max_entries {
                let oldest = entries
                    .iter()
                    .min_by_key(|(_, entry)| entry.stored_at)
                    .map(|(k, _)| k.clone());
                match oldest {
                    Some(old_key) => {
                        entries.remove(&old_key);
                    }
                    None => break,
                }
            }
        }
        entries.insert(
            key,
            CacheEntry {
                answer,
                stored_at: now,
                expires_at: now + ttl,
            },
        );
    }
}
