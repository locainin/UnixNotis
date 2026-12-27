//! Command slider polling and deadline decisions

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::ui::widgets::command_runtime::backoff::{RefreshBackoff, INFLIGHT_REFRESH_RECHECK};
use crate::ui::widgets::command_runtime::watch::{needs_polling, CommandWatch};
use crate::ui::widgets::refresh::RefreshGate;

pub(in super::super) fn next_poll_in(
    watch_handle: &RefCell<Option<CommandWatch>>,
    refresh_gate: &RefreshGate,
    refresh_backoff: &Rc<RefCell<RefreshBackoff>>,
    now: Instant,
    base_interval: Duration,
) -> Option<Duration> {
    if !needs_polling(watch_handle) {
        return None;
    }

    if refresh_gate.is_in_flight() {
        // A slow command only needs a health check while its worker is still running
        return Some(INFLIGHT_REFRESH_RECHECK);
    }

    refresh_backoff.borrow().next_due_in(now).or(Some(
        Duration::ZERO.max(base_interval.min(Duration::from_millis(1))),
    ))
}

#[cfg(test)]
#[path = "tests/poll.rs"]
mod tests;
