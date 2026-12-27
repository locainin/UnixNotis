use std::time::Duration;

use super::{ClickCooldown, RevealGate};

#[gtk::test]
fn click_cooldown_rejects_bursts_and_reopens_after_its_timeout() {
    let guard = ClickCooldown::new(Duration::ZERO);

    assert!(guard.try_start());
    assert!(!guard.try_start());

    let context = gtk::glib::MainContext::default();
    while context.pending() {
        context.iteration(false);
    }
    assert!(guard.try_start());
}

#[gtk::test]
fn retired_reveal_cannot_end_a_new_hold() {
    use gtk::prelude::*;
    let button = gtk::ToggleButton::new();
    let revealer = gtk::Revealer::new();
    revealer.set_transition_duration(1);
    let gate = RevealGate::new(&button, &revealer);
    assert!(gate.try_start(&button, &revealer));
    gate.release(&button);
    assert!(button.is_sensitive());
    revealer.set_transition_duration(5000);
    assert!(gate.try_start(&button, &revealer));
    std::thread::sleep(Duration::from_millis(5));
    drain_main_context();
    assert!(!button.is_sensitive());
    assert!(!gate.try_start(&button, &revealer));
    gate.release(&button);
}

fn drain_main_context() {
    let context = gtk::glib::MainContext::default();
    while context.pending() {
        context.iteration(false);
    }
}
