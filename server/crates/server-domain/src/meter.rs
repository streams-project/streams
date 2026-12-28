//! Calls per minute for a key, checked before any lookup.

use std::collections::HashMap;
use std::sync::Mutex;

/// What a meter counts by. Standard hasher on purpose: the keys come from callers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MeterKey {
    /// The one trusted address header, set by the front proxy.
    Address(String),
    /// A sign in attempt on one account name.
    Account(String),
}

/// A fixed one minute window per key.
#[derive(Debug)]
pub struct Meter {
    per_minute: u32,
    windows: Mutex<HashMap<MeterKey, (u64, u32)>>,
}

/// Most keys held before old windows are swept.
const MAX_KEYS: usize = 100_000;

impl Meter {
    /// A meter with a limit per minute.
    #[must_use]
    pub fn new(per_minute: u32) -> Self {
        Self {
            per_minute,
            windows: Mutex::new(HashMap::new()),
        }
    }

    /// Count one call. `Err` holds the seconds to wait.
    ///
    /// # Errors
    /// The seconds left in this window when the limit was passed.
    pub fn check(&self, key: MeterKey, now_ms: u64) -> Result<(), u32> {
        let minute = now_ms / 60_000;
        let mut windows = self
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if windows.len() >= MAX_KEYS {
            windows.retain(|_, (window, _)| *window == minute);
        }
        let entry = windows.entry(key).or_insert((minute, 0));
        if entry.0 != minute {
            *entry = (minute, 0);
        }
        if entry.1 >= self.per_minute {
            let left = 60 - (now_ms / 1000) % 60;
            return Err(u32::try_from(left).unwrap_or(60));
        }
        entry.1 += 1;
        Ok(())
    }
}

/// Wrong answers from one caller before it has to wait.
const FREE_WRONG: u32 = 5;
/// The first wait, which doubles with each wrong answer after it.
const FIRST_WAIT_MS: u64 = 60_000;
/// The longest wait. It is an hour and not a day because a home, a school or a phone network can
/// share one address, and one person's mistakes must not close the door on the rest of them.
const LONGEST_WAIT_MS: u64 = 60 * 60_000;
/// A caller that has been quiet this long starts again with nothing against it.
const FORGET_MS: u64 = 24 * 60 * 60_000;

#[derive(Clone, Copy, Debug, Default)]
struct Wrongs {
    count: u32,
    last_ms: u64,
    closed_until_ms: u64,
}

/// Slows whoever keeps answering wrongly: five wrong answers are free, then each one costs a wait
/// twice as long as the last, up to an hour. About 34 wrong answers fit in the first day.
///
/// A try is counted when it starts and given back when it was right, so many tries sent at once
/// cannot all pass before the first of them is found wrong.
#[derive(Debug, Default)]
pub struct Slowdown {
    callers: Mutex<HashMap<MeterKey, Wrongs>>,
}

impl Slowdown {
    /// Start one try, counted as wrong until [`Slowdown::give_back`] says otherwise.
    ///
    /// # Errors
    /// The seconds this caller still has to wait.
    pub fn start(&self, key: MeterKey, now_ms: u64) -> Result<(), u32> {
        let mut callers = self
            .callers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if callers.len() >= MAX_KEYS {
            callers.retain(|_, held| now_ms.saturating_sub(held.last_ms) < FORGET_MS);
        }
        let held = callers.entry(key).or_default();
        if now_ms.saturating_sub(held.last_ms) >= FORGET_MS {
            *held = Wrongs::default();
        }
        if held.closed_until_ms > now_ms {
            let left = (held.closed_until_ms - now_ms).div_ceil(1000);
            return Err(u32::try_from(left).unwrap_or(u32::MAX));
        }
        held.count = held.count.saturating_add(1);
        held.last_ms = now_ms;
        if let Some(over) = held.count.checked_sub(FREE_WRONG) {
            let wait = FIRST_WAIT_MS.saturating_mul(1 << over.min(16));
            held.closed_until_ms = now_ms + wait.min(LONGEST_WAIT_MS);
        }
        Ok(())
    }

    /// Take back the try that [`Slowdown::start`] counted: it was right, or nobody could say.
    /// Earlier wrong answers stay, or one right answer of an attacker's own would clear them.
    pub fn give_back(&self, key: &MeterKey) {
        let mut callers = self
            .callers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(held) = callers.get_mut(key) {
            held.count = held.count.saturating_sub(1);
            held.closed_until_ms = 0;
        }
    }
}

/// The part of an address one household or machine holds: all of an IPv4 address, and the first
/// 64 bits of an IPv6 one, since whoever has one of those has all the addresses under it.
#[must_use]
pub fn network_of(address: &str) -> String {
    match address.parse::<core::net::Ipv6Addr>() {
        Ok(ip) => match ip.to_ipv4_mapped() {
            Some(four) => four.to_string(),
            None => {
                let [a, b, c, d, ..] = ip.segments();
                format!("{a:x}:{b:x}:{c:x}:{d:x}::/64")
            }
        },
        Err(_) => address.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_wrong_answers_are_free_and_then_each_wait_is_twice_the_last() {
        let slow = Slowdown::default();
        let key = || MeterKey::Address("a".into());
        for _ in 0..5 {
            assert_eq!(slow.start(key(), 0), Ok(()));
        }
        assert_eq!(slow.start(key(), 0), Err(60));
        assert_eq!(slow.start(key(), 59_999), Err(1));
        assert_eq!(slow.start(key(), 60_000), Ok(()));
        assert_eq!(slow.start(key(), 60_000), Err(120));
        // Somebody else is not slowed.
        assert_eq!(slow.start(MeterKey::Address("b".into()), 60_000), Ok(()));
    }

    #[test]
    fn a_day_of_guessing_from_one_place_stays_under_forty_tries() {
        let slow = Slowdown::default();
        let mut passed = 0;
        for second in 0..86_400_u64 {
            if slow
                .start(MeterKey::Address("a".into()), second * 1000)
                .is_ok()
            {
                passed += 1;
            }
        }
        assert!((30..40).contains(&passed), "{passed} tries in a day");
    }

    #[test]
    fn a_right_answer_costs_nothing_and_forgives_nothing() {
        let slow = Slowdown::default();
        let key = MeterKey::Address("a".into());
        for _ in 0..50 {
            assert_eq!(slow.start(key.clone(), 0), Ok(()));
            slow.give_back(&key);
        }
        for _ in 0..4 {
            assert_eq!(slow.start(key.clone(), 0), Ok(()));
        }
        assert_eq!(slow.start(key.clone(), 0), Ok(()));
        slow.give_back(&key);
        assert_eq!(slow.start(key.clone(), 0), Ok(()));
        assert_eq!(slow.start(key.clone(), 0), Err(60));
        // A quiet day clears it.
        assert_eq!(slow.start(key.clone(), FORGET_MS), Ok(()));
        assert_eq!(slow.start(key, FORGET_MS), Ok(()));
    }

    #[test]
    fn one_ipv6_household_is_one_network() {
        assert_eq!(
            network_of("2001:db8:1:2::1"),
            network_of("2001:db8:1:2:ffff::9")
        );
        assert_ne!(network_of("2001:db8:1:2::1"), network_of("2001:db8:1:3::1"));
        assert_eq!(network_of("::ffff:198.51.100.7"), "198.51.100.7");
        assert_eq!(network_of("198.51.100.7"), "198.51.100.7");
        assert_eq!(network_of("?"), "?");
    }

    #[test]
    fn tmt7_the_limit_holds_inside_a_minute_and_clears_after_it() {
        let meter = Meter::new(2);
        let key = || MeterKey::Address("a".into());
        assert!(meter.check(key(), 0).is_ok());
        assert!(meter.check(key(), 1).is_ok());
        assert_eq!(meter.check(key(), 2), Err(60));
        assert!(meter.check(key(), 60_000).is_ok());
    }
}
