//! A provider and its circuit breaker. Repeated failures or rate limits rest it, and recovery
//! opens with a single half-open probe before full traffic resumes.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use contract::finder::SlotHealth;
use contract::hello::ServiceState;

use crate::{Failed, Provider};

/// Default failures in a row before a provider rests.
pub(crate) const DEFAULT_FAILURES_TO_REST: u32 = 5;
/// Default duration a provider rests before a half-open probe.
pub(crate) const DEFAULT_REST: Duration = Duration::from_secs(60);

const MIN_RATE_LIMIT_REST: Duration = Duration::from_secs(5);
const MAX_RATE_LIMIT_REST: Duration = Duration::from_secs(3600);

#[derive(Default)]
struct State {
    failures: u32,
    resting_until: Option<Instant>,
    probe_in_flight: bool,
}

pub(crate) struct Slot {
    pub(crate) provider: Arc<dyn Provider>,
    failures_to_rest: u32,
    rest: Duration,
    state: Mutex<State>,
}

impl Slot {
    pub(crate) fn new(provider: Arc<dyn Provider>, failures_to_rest: u32, rest: Duration) -> Self {
        Self {
            provider,
            failures_to_rest: failures_to_rest.max(1),
            rest,
            state: Mutex::new(State::default()),
        }
    }

    /// True when this slot is healthy or eligible for a half-open probe.
    pub(crate) fn working(&self) -> bool {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .resting_until
            .is_none_or(|until| Instant::now() >= until)
    }

    /// Acquire permission to dispatch one request to this slot.
    ///
    /// When closed, always returns `true`. When open and still resting, returns `false`. When
    /// rest has expired (half-open), admits exactly one concurrent probe until it completes.
    pub(crate) fn try_acquire(&self) -> bool {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        match state.resting_until {
            None => true,
            Some(until) if Instant::now() < until => false,
            Some(_) => {
                if state.probe_in_flight {
                    false
                } else {
                    state.probe_in_flight = true;
                    true
                }
            }
        }
    }

    pub(crate) fn succeeded(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.failures = 0;
        state.resting_until = None;
        state.probe_in_flight = false;
    }

    pub(crate) fn failed(&self, err: &Failed) {
        let name = self.provider.name();
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let was_probe = state.probe_in_flight;
        state.probe_in_flight = false;
        eprintln!("provider {name} failed: {}", err.0);

        if let Some(retry_after) = err.retry_after() {
            let delay = retry_after.clamp(MIN_RATE_LIMIT_REST, MAX_RATE_LIMIT_REST);
            state.failures = state.failures.saturating_add(1);
            state.resting_until = Some(Instant::now() + delay);
            eprintln!(
                "provider {name} rate-limited, resting for {}s",
                delay.as_secs()
            );
            return;
        }

        if was_probe {
            state.failures = self.failures_to_rest;
            state.resting_until = Some(Instant::now() + self.rest);
            eprintln!(
                "provider {name} half-open probe failed, resting for {}s",
                self.rest.as_secs()
            );
            return;
        }

        state.failures = state.failures.saturating_add(1);
        if state.failures >= self.failures_to_rest {
            state.failures = 0;
            state.resting_until = Some(Instant::now() + self.rest);
            eprintln!("provider {name} rests for {}s", self.rest.as_secs());
        }
    }

    pub(crate) fn health(&self) -> SlotHealth {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        match state.resting_until {
            None => SlotHealth {
                name: self.provider.name().to_owned(),
                state: ServiceState::Ready,
                consecutive_failures: (state.failures > 0).then_some(state.failures),
                resting_remaining_s: None,
            },
            Some(until) if now < until => {
                let remaining = until.saturating_duration_since(now).as_secs().max(1);
                SlotHealth {
                    name: self.provider.name().to_owned(),
                    state: ServiceState::Degraded,
                    consecutive_failures: (state.failures > 0).then_some(state.failures),
                    resting_remaining_s: Some(u32::try_from(remaining).unwrap_or(u32::MAX)),
                }
            }
            Some(_) => SlotHealth {
                name: self.provider.name().to_owned(),
                state: ServiceState::Degraded,
                consecutive_failures: None,
                resting_remaining_s: Some(0),
            },
        }
    }
}
