//! Refresh coordination shared by command sliders and toggles

use std::cell::Cell;
use std::rc::Rc;

#[derive(Clone, Copy, Default)]
enum Phase {
    #[default]
    Idle,
    Running,
    Pending,
}

#[derive(Clone, Default)]
pub(super) struct RefreshGate(Rc<Cell<Phase>>);

impl RefreshGate {
    pub(super) fn begin_or_queue(&self) -> bool {
        // A burst during a running probe needs just one follow-up
        if self.is_in_flight() {
            self.0.set(Phase::Pending);
            return false;
        }
        self.0.set(Phase::Running);
        true
    }

    pub(super) fn finish(&self) -> bool {
        matches!(self.0.replace(Phase::Idle), Phase::Pending)
    }

    pub(super) fn is_in_flight(&self) -> bool {
        !matches!(self.0.get(), Phase::Idle)
    }
}

pub(super) fn next_refresh_generation(generation: &Cell<u64>) -> u64 {
    // Only equality matters when discarding stale completions
    let next = generation.get().wrapping_add(1);
    generation.set(next);
    next
}

#[cfg(test)]
#[path = "tests/refresh.rs"]
mod tests;
