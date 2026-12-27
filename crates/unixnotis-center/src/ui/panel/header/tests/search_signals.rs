use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;

use super::{
    connect_filter_entry, connect_search_toggle, connect_widget_collapse_toggle, set_search_open,
};
use crate::control::UiEvent;

#[gtk::test]
fn filter_change_releases_the_sender_on_shutdown() {
    let entry = gtk::SearchEntry::new();
    let (sender, receiver) = async_channel::bounded(1);
    let observer = sender.clone();
    drop(receiver);
    connect_filter_entry(&entry, sender);
    entry.emit_by_name::<()>("search-changed", &[]);
    drop(entry);
    let context = gtk::glib::MainContext::default();
    while context.pending() {
        context.iteration(false);
    }
    assert_eq!(observer.sender_count(), 1);
}

#[gtk::test]
fn stop_search_closes_revealer_and_clears_filter_immediately() {
    let toggle = gtk::ToggleButton::new();
    let revealer = gtk::Revealer::new();
    let entry = gtk::SearchEntry::new();
    revealer.set_child(Some(&entry));
    let (event_tx, event_rx) = async_channel::bounded(4);
    connect_filter_entry(&entry, event_tx);
    connect_search_toggle(&toggle, &revealer, &entry, Rc::new(Cell::new(false)));

    toggle.set_active(true);
    entry.set_text("urgent");
    assert!(matches!(
        next_header_event(&event_rx),
        UiEvent::FilterChanged
    ));

    entry.emit_stop_search();

    assert!(toggle.is_sensitive());
    assert!(!toggle.is_active());
    assert!(!revealer.reveals_child());
    assert!(entry.text().is_empty());
    assert!(matches!(
        next_header_event(&event_rx),
        UiEvent::FilterChanged
    ));
}

#[gtk::test]
fn guarded_search_toggle_synchronizes_revealer_state() {
    let toggle = gtk::ToggleButton::new();
    let revealer = gtk::Revealer::new();
    let entry = gtk::SearchEntry::new();
    let guard = Rc::new(Cell::new(true));
    connect_search_toggle(&toggle, &revealer, &entry, guard);

    toggle.set_active(true);

    assert!(toggle.is_active());
    assert!(revealer.reveals_child());

    entry.set_text("urgent");
    toggle.set_active(false);

    assert!(!toggle.is_active());
    assert!(!revealer.reveals_child());
    assert!(entry.text().is_empty());
}

#[gtk::test]
fn rapid_search_toggle_restores_the_last_accepted_state() {
    let toggle = gtk::ToggleButton::new();
    let revealer = gtk::Revealer::new();
    let entry = gtk::SearchEntry::new();
    entry.set_text("urgent");
    connect_search_toggle(&toggle, &revealer, &entry, Rc::new(Cell::new(false)));

    toggle.set_active(true);
    assert_eq!(entry.selection_bounds(), Some((0, 6)));
    toggle.set_active(false);

    assert!(toggle.is_active());
    assert!(revealer.reveals_child());
    assert_eq!(entry.text(), "urgent");
}

#[gtk::test]
fn programmatic_panel_close_keeps_search_closed_for_the_next_open() {
    let toggle = gtk::ToggleButton::new();
    let revealer = gtk::Revealer::new();
    let entry = gtk::SearchEntry::new();
    let guard = Rc::new(Cell::new(false));
    connect_search_toggle(&toggle, &revealer, &entry, guard.clone());

    toggle.set_active(true);
    entry.set_text("urgent");
    set_search_open(&toggle, &revealer, &entry, guard.as_ref(), false);

    // Reopening the panel does not mutate search state
    assert!(!toggle.is_active());
    assert!(!revealer.reveals_child());
    assert!(entry.text().is_empty());
}

#[gtk::test]
fn programmatic_search_sync_preserves_an_outer_guard_scope() {
    let toggle = gtk::ToggleButton::new();
    let revealer = gtk::Revealer::new();
    let entry = gtk::SearchEntry::new();
    let guard = Cell::new(true);

    set_search_open(&toggle, &revealer, &entry, &guard, true);

    assert!(guard.get());
    assert!(toggle.is_active());
    assert!(revealer.reveals_child());
}

#[gtk::test]
fn stop_search_closes_a_preexisting_toggle_revealer_mismatch() {
    let toggle = gtk::ToggleButton::new();
    let revealer = gtk::Revealer::new();
    let entry = gtk::SearchEntry::new();
    revealer.set_reveal_child(true);
    entry.set_text("urgent");
    connect_search_toggle(&toggle, &revealer, &entry, Rc::new(Cell::new(false)));

    entry.emit_stop_search();

    assert!(!toggle.is_active());
    assert!(!revealer.reveals_child());
    assert!(entry.text().is_empty());
}

#[gtk::test]
fn widget_toggle_rejects_a_burst_and_requests_a_refresh() {
    let toggle = gtk::ToggleButton::new();
    let revealer = gtk::Revealer::new();
    revealer.set_transition_duration(180);
    let (event_tx, event_rx) = async_channel::bounded(2);
    connect_widget_collapse_toggle(&toggle, &revealer, event_tx);

    toggle.set_active(true);
    assert!(!toggle.is_sensitive());
    toggle.set_active(false);

    // The rejected edge rolls back immediately to the accepted visual state
    assert!(toggle.is_active());
    assert!(matches!(
        next_header_event(&event_rx),
        UiEvent::WidgetsToggled
    ));
}

#[gtk::test]
fn reduced_motion_search_toggle_accepts_an_immediate_reversal() {
    let toggle = gtk::ToggleButton::new();
    let revealer = gtk::Revealer::new();
    revealer.set_transition_duration(0);
    let entry = gtk::SearchEntry::new();
    connect_search_toggle(&toggle, &revealer, &entry, Rc::new(Cell::new(false)));

    toggle.set_active(true);
    toggle.set_active(false);

    assert!(!toggle.is_active());
    assert!(!revealer.reveals_child());
    assert!(toggle.is_sensitive());
}

#[gtk::test]
fn reduced_motion_widget_toggle_accepts_the_latest_state_without_a_cooldown() {
    let toggle = gtk::ToggleButton::new();
    let revealer = gtk::Revealer::new();
    revealer.set_transition_duration(0);
    let (event_tx, event_rx) = async_channel::bounded(2);
    connect_widget_collapse_toggle(&toggle, &revealer, event_tx);

    toggle.set_active(true);
    toggle.set_active(false);

    assert!(!toggle.is_active());
    assert!(toggle.is_sensitive());
    assert!(matches!(
        next_header_event(&event_rx),
        UiEvent::WidgetsToggled
    ));
    assert!(event_rx.is_empty());
}

fn next_header_event(event_rx: &async_channel::Receiver<UiEvent>) -> UiEvent {
    let deadline = Instant::now() + Duration::from_secs(1);
    let context = gtk::glib::MainContext::default();
    loop {
        while context.pending() {
            context.iteration(false);
        }
        if let Ok(event) = event_rx.try_recv() {
            return event;
        }
        assert!(Instant::now() < deadline, "missing header event");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[gtk::test]
fn search_handlers_release_the_entry_after_panel_teardown() {
    let search = super::build_panel_search(&unixnotis_core::PanelConfig::default());
    let toggle = gtk::ToggleButton::new();
    connect_search_toggle(
        &toggle,
        &search.revealer,
        &search.entry,
        Rc::new(Cell::new(false)),
    );
    let entry = search.entry.downgrade();
    drop(toggle);
    drop(search);
    assert!(entry.upgrade().is_none());
}

#[gtk::test]
fn a_busy_panel_queues_one_search_refresh_for_a_burst() {
    let entry = gtk::SearchEntry::new();
    let (sender, receiver) = async_channel::bounded(1);
    sender
        .try_send(UiEvent::RefreshWidgets)
        .expect("fill channel");
    connect_filter_entry(&entry, sender);
    let context = gtk::glib::MainContext::default();

    // Keep the channel full across separate turns of the GTK main loop
    for _ in 0..3 {
        entry.emit_by_name::<()>("search-changed", &[]);
        while context.pending() {
            context.iteration(false);
        }
    }

    assert!(matches!(receiver.try_recv(), Ok(UiEvent::RefreshWidgets)));
    assert!(matches!(
        next_header_event(&receiver),
        UiEvent::FilterChanged
    ));
    while context.pending() {
        context.iteration(false);
    }
    assert!(receiver.is_empty());
}
