//! Small UI-side guards for bursty button and toggle input
//!
//! These helpers keep repeated clicks from spawning redundant work while still
//! letting the newest user intent win when toggles bounce quickly

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;

#[derive(Clone)]
pub(in crate::ui) struct ClickCooldown {
    // Block state answers whether a new click may start
    blocked: Rc<Cell<bool>>,
    duration: Duration,
}

impl ClickCooldown {
    pub(in crate::ui) fn new(duration: Duration) -> Self {
        Self {
            blocked: Rc::new(Cell::new(false)),
            duration,
        }
    }

    pub(in crate::ui) fn try_start(&self) -> bool {
        if self.blocked.replace(true) {
            return false;
        }
        let blocked = self.blocked.clone();
        glib::timeout_add_local_once(self.duration, move || blocked.set(false));
        true
    }
}

#[derive(Clone, Default)]
pub(in crate::ui) struct RevealGate {
    // One source owns the transition and the temporary button sensitivity change
    pending: Rc<RefCell<Option<glib::SourceId>>>,
}

impl RevealGate {
    pub(in crate::ui) fn new(button: &gtk::ToggleButton, revealer: &gtk::Revealer) -> Self {
        let gate = Self::default();
        let reset = gate.clone();
        let weak = button.downgrade();
        revealer.connect_transition_duration_notify(move |_| {
            // Live timing changes invalidate the previous hold, including reduced motion
            if let Some(button) = weak.upgrade() {
                reset.release(&button);
            }
        });
        gate
    }

    pub(in crate::ui) fn try_start(
        &self,
        button: &gtk::ToggleButton,
        revealer: &gtk::Revealer,
    ) -> bool {
        if self.pending.borrow().is_some() {
            return false;
        }
        let duration_ms = revealer.transition_duration();
        if duration_ms == 0 {
            return true;
        }
        button.set_sensitive(false);
        let pending = self.pending.clone();
        let weak = button.downgrade();
        let source = glib::timeout_add_local_once(
            Duration::from_millis(u64::from(duration_ms)),
            move || {
                pending.take();
                if let Some(button) = weak.upgrade() {
                    button.set_sensitive(true);
                }
            },
        );
        self.pending.replace(Some(source));
        true
    }

    pub(in crate::ui) fn release(&self, button: &gtk::ToggleButton) {
        if let Some(source) = self.pending.take() {
            source.remove();
            button.set_sensitive(true);
        }
    }
}

#[cfg(test)]
#[path = "tests/input.rs"]
mod tests;
