use super::{Confirmation, MAX_CONFIRM_DELAY, MIN_CONFIRM_DELAY};
use gtk::prelude::*;
use std::time::{Duration, Instant};
use unixnotis_core::ApplicationActionPolicy::Confirm;

#[gtk::test]
fn stale_expiry_preserves_a_new_confirmation() {
    let button = gtk::Button::with_label("Archive");
    let state = Confirmation::new(&button);
    let first = Instant::now();
    assert_eq!(state.activate(&button, Confirm, first), None);
    assert_eq!(
        state.activate(
            &button,
            Confirm,
            first + MIN_CONFIRM_DELAY.saturating_sub(Duration::from_nanos(1))
        ),
        None
    );
    assert_eq!(
        state.activate(&button, Confirm, first + MIN_CONFIRM_DELAY),
        Some(true)
    );
    assert_eq!(button.label().as_deref(), Some("Archive"));

    let second = first + Duration::from_secs(1);
    assert_eq!(state.activate(&button, Confirm, second), None);
    state.expire(&button, first);
    assert_eq!(button.label().as_deref(), Some("Confirm Archive"));
    assert!(button.tooltip_text().is_some());
    state.expire(&button, second);
    assert_eq!(button.label().as_deref(), Some("Archive"));
    assert!(button.tooltip_text().is_none());
}

#[gtk::test]
fn delayed_main_loop_cannot_extend_confirmation() {
    let button = gtk::Button::with_label("Open");
    let state = Confirmation::new(&button);
    let now = Instant::now();
    assert_eq!(state.activate(&button, Confirm, now), None);
    assert_eq!(
        state.activate(&button, Confirm, now + MAX_CONFIRM_DELAY),
        Some(true)
    );
    let next = now + MAX_CONFIRM_DELAY + Duration::from_secs(1);
    assert_eq!(state.activate(&button, Confirm, next), None);
    assert_eq!(
        state.activate(
            &button,
            Confirm,
            next + MAX_CONFIRM_DELAY + Duration::from_nanos(1)
        ),
        None
    );
    assert_eq!(button.label().as_deref(), Some("Open"));
}
