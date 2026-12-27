//! Confirmation timing and feedback shared by popup and panel action buttons

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::{glib, prelude::*};
use unixnotis_core::ApplicationActionPolicy;

use super::{action_activation, ActionActivation};

const MIN_CONFIRM_DELAY: Duration = Duration::from_millis(350);
const MAX_CONFIRM_DELAY: Duration = Duration::from_secs(5);

/// Apply the surface's click cooldown before advancing the confirmation state
pub fn connect_action_button(
    button: &gtk::Button,
    policy: ApplicationActionPolicy,
    accept_click: impl Fn() -> bool + 'static,
    invoke: impl Fn(bool) + 'static,
) {
    let state = Confirmation::new(button);
    button.connect_clicked(move |button| {
        if accept_click() {
            if let Some(confirmed) = state.activate(button, policy, Instant::now()) {
                invoke(confirmed);
            }
        }
    });
}

struct Confirmation {
    label: glib::GString,
    armed_at: Cell<Option<Instant>>,
}

impl Confirmation {
    fn new(button: &gtk::Button) -> Rc<Self> {
        Rc::new(Self {
            label: button.label().unwrap_or_default(),
            armed_at: Cell::new(None),
        })
    }

    fn activate(
        self: &Rc<Self>,
        button: &gtk::Button,
        policy: ApplicationActionPolicy,
        now: Instant,
    ) -> Option<bool> {
        let armed_at = self.armed_at.get();
        match action_activation(policy, armed_at.is_some()) {
            ActionActivation::Denied => None,
            ActionActivation::ArmConfirmation => {
                self.armed_at.set(Some(now));
                set_label(
                    button,
                    &format!("Confirm {}", self.label),
                    Some("Activate again to confirm"),
                );
                // A removed row should release its command sender immediately
                let button = button.downgrade();
                let state = Rc::clone(self);
                glib::timeout_add_local_once(MAX_CONFIRM_DELAY, move || {
                    if let Some(button) = button.upgrade() {
                        state.expire(&button, now);
                    }
                });
                None
            }
            ActionActivation::Invoke { confirmed } => {
                if confirmed {
                    let elapsed = now.duration_since(armed_at?);
                    // Leave accidental double clicks armed for a deliberate retry
                    if elapsed < MIN_CONFIRM_DELAY {
                        return None;
                    }
                    self.reset(button);
                    // GTK may still be waiting to deliver the expiry callback
                    return (elapsed <= MAX_CONFIRM_DELAY).then_some(true);
                }
                self.reset(button);
                Some(false)
            }
        }
    }

    fn expire(&self, button: &gtk::Button, start: Instant) {
        // A previous cycle's timeout must not clear a newer confirmation
        if self.armed_at.get() == Some(start) {
            self.reset(button);
        }
    }

    fn reset(&self, button: &gtk::Button) {
        self.armed_at.set(None);
        set_label(button, &self.label, None);
    }
}

fn set_label(button: &gtk::Button, label: &str, tooltip: Option<&str>) {
    button.set_label(label);
    button.set_tooltip_text(tooltip);
    button.update_property(&[gtk::accessible::Property::Label(label)]);
}

#[cfg(test)]
#[path = "tests/confirmation.rs"]
mod tests;
