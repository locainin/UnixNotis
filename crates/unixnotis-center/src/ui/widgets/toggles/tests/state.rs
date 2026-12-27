use crate::ui::widgets::refresh::RefreshGate;

#[gtk::test]
fn refresh_applies_active_class_without_dispatching_an_action() {
    use gtk::prelude::*;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};
    use unixnotis_core::{css::hooks, CommandSpec};

    let button = gtk::ToggleButton::new();
    let guard = Rc::new(Cell::new(false));
    let signal_guard = guard.clone();
    let dispatched = Rc::new(Cell::new(false));
    let signal_dispatched = dispatched.clone();
    button.connect_toggled(move |_| {
        if !signal_guard.get() {
            signal_dispatched.set(true);
        }
    });

    let gate = RefreshGate::default();
    super::refresh_toggle_state(
        &CommandSpec::direct("printf", ["active"]),
        None,
        &button,
        &guard,
        &Rc::new(Cell::new(0)),
        &gate,
    );

    let deadline = Instant::now() + Duration::from_secs(3);
    while !button.is_active() && Instant::now() < deadline {
        glib::MainContext::default().iteration(false);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(button.is_active());
    assert!(button.has_css_class(hooks::shared_state::ACTIVE));
    assert!(!guard.get());
    assert!(!dispatched.get());
    assert!(!gate.is_in_flight());
}
