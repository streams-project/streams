//! The timer port, on the browser's timeouts.

use contract::core_msg::{EventBody, TimerOp};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;

use crate::host::{answer, step, window, with_host};

/// A browser `setTimeout` handle paired with its Rust closure so cancelling or dropping the
/// timeout frees both the timer and the wasm-bindgen callback instead of leaking via
/// `Closure::once_into_js`.
pub struct Timeout {
    handle: i32,
    _closure: Closure<dyn FnMut()>,
}

impl Timeout {
    /// Schedule `then` to run once after `ms` milliseconds. Dropping the returned handle cancels
    /// the timeout and frees the closure.
    #[must_use]
    pub fn set(ms: i32, then: impl FnOnce() + 'static) -> Option<Self> {
        let mut cell = Some(then);
        let closure = Closure::<dyn FnMut()>::new(move || {
            if let Some(work) = cell.take() {
                work();
            }
        });
        let handle = window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                closure.as_ref().unchecked_ref(),
                ms,
            )
            .ok()?;
        Some(Self {
            handle,
            _closure: closure,
        })
    }
}

impl Drop for Timeout {
    fn drop(&mut self) {
        window().clear_timeout_with_handle(self.handle);
    }
}

pub fn perform(id: String, op: TimerOp, after_ms: Option<u64>) {
    if op == TimerOp::Clear {
        with_host(|host| host.timers.remove(&id));
        return;
    }
    let key = id.clone();
    let after = after_ms.unwrap_or(0).min(i32::MAX as u64) as i32;
    let timeout = Timeout::set(after, move || {
        with_host(|host| host.timers.remove(&key));
        step(vec![answer(key, EventBody::TimerFired)]);
    });
    if let Some(timeout) = timeout {
        with_host(|host| host.timers.insert(id, timeout));
    }
}
