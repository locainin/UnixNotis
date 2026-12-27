//! Panel search construction, filtering, and reveal wiring

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use unixnotis_core::{css::hooks, PanelConfig};

use crate::control::UiEvent;
use crate::ui::panel::behavior::input::RevealGate;

pub(in crate::ui) struct PanelSearchWidgets {
    pub(in crate::ui) revealer: gtk::Revealer,
    pub(in crate::ui) entry: gtk::SearchEntry,
    pub(in crate::ui) magnifier: gtk::Image,
    pub(in crate::ui) clear_button: gtk::Button,
}

pub(super) fn build_panel_search(config: &PanelConfig) -> PanelSearchWidgets {
    let search_shell = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    search_shell.add_css_class(hooks::panel_shell::SEARCH_SHELL);
    search_shell.set_hexpand(true);

    let leading_accent = gtk::Box::new(gtk::Orientation::Vertical, 0);
    leading_accent.add_css_class(hooks::panel_shell::SEARCH_ACCENT);
    leading_accent.add_css_class(hooks::panel_shell::TICK_TOP_LEFT);

    let star_accent = gtk::Label::new(Some("*"));
    star_accent.add_css_class(hooks::panel_shell::SEARCH_STAR);

    let magnifier = gtk::Image::from_icon_name(&config.search_magnifier_icon);
    magnifier.add_css_class(hooks::panel_shell::SEARCH_MAGNIFIER);
    magnifier.set_accessible_role(gtk::AccessibleRole::Presentation);

    let search_entry = gtk::SearchEntry::new();
    search_entry.add_css_class(hooks::panel_shell::SEARCH);
    // Native image children are suppressed by internal structure CSS so owned siblings stay unique
    search_entry.add_css_class(hooks::panel_shell::SEARCH_OWNED_ICONS);
    // Placeholder text keeps the intent obvious before the first query
    search_entry.set_placeholder_text(Some(&config.search_placeholder));
    search_entry.set_hexpand(true);
    search_entry.set_tooltip_text(Some("Type to filter notifications"));

    let clear_button = gtk::Button::from_icon_name("edit-clear-symbolic");
    clear_button.add_css_class(hooks::panel_shell::SEARCH_CLEAR);
    clear_button.set_tooltip_text(Some("Clear search"));
    clear_button.set_visible(false);
    let clear_entry = search_entry.downgrade();
    clear_button.connect_clicked(move |_| {
        if let Some(entry) = clear_entry.upgrade() {
            entry.set_text("");
        }
    });
    let visible_clear = clear_button.clone();
    search_entry.connect_changed(move |entry| {
        // The clear action exists only while a query can be removed
        visible_clear.set_visible(!entry.text().is_empty());
    });

    search_shell.append(&leading_accent);
    search_shell.append(&magnifier);
    search_shell.append(&search_entry);
    search_shell.append(&clear_button);
    search_shell.append(&star_accent);

    let search_revealer = gtk::Revealer::new();
    search_revealer.add_css_class(hooks::panel_shell::SEARCH_REVEALER);
    // Slide-down matches the rest of the panel reveal motion
    search_revealer.set_transition_type(gtk::RevealerTransitionType::SlideDown);
    search_revealer.set_transition_duration(config.reveal_duration_ms);
    search_revealer.set_reveal_child(config.search_visible);
    search_revealer.set_child(Some(&search_shell));

    PanelSearchWidgets {
        revealer: search_revealer,
        entry: search_entry,
        magnifier,
        clear_button,
    }
}

pub(in crate::ui) fn connect_widget_collapse_toggle(
    focus_toggle: &gtk::ToggleButton,
    widget_revealer: &gtk::Revealer,
    event_tx: async_channel::Sender<UiEvent>,
) -> gtk::glib::SignalHandlerId {
    let notify = header_notifier(event_tx, || UiEvent::WidgetsToggled);
    let collapse_click_gate = RevealGate::new(focus_toggle, widget_revealer);
    // Restore guard prevents a rejected click rollback from re-entering this handler
    let collapse_restore = Rc::new(Cell::new(false));
    let collapse_revealer = widget_revealer.clone();

    focus_toggle.connect_toggled(move |button| {
        if collapse_restore.replace(false) {
            return;
        }

        let collapsed = button.is_active();
        // Ignore clicks while the previous reveal animation is still changing layout
        if !collapse_click_gate.try_start(button, &collapse_revealer) {
            // A toggle signal always represents a change, so the prior target is its inverse
            collapse_restore.set(true);
            button.set_active(!collapsed);
            return;
        }

        notify();
    })
}

pub(in crate::ui) fn connect_panel_reveals(
    widgets: &gtk::Revealer,
    search: &gtk::Revealer,
    event_tx: async_channel::Sender<UiEvent>,
) {
    // The target changes before GTK can measure the final height of an animated section
    let notify = Rc::new(header_notifier(event_tx, || UiEvent::PanelRevealed));
    for revealer in [widgets, search] {
        let notify = notify.clone();
        revealer.connect_child_revealed_notify(move |_| notify());
    }
}

pub(in crate::ui) fn connect_filter_entry(
    search_entry: &gtk::SearchEntry,
    event_tx: async_channel::Sender<UiEvent>,
) {
    let notify = header_notifier(event_tx, || UiEvent::FilterChanged);
    search_entry.connect_search_changed(move |_| notify());
}

// One outstanding send per control absorbs bursts even when the UI queue is full
// The receiver reads the current widget value, so a later edit always wins
fn header_notifier(sender: async_channel::Sender<UiEvent>, event: fn() -> UiEvent) -> impl Fn() {
    let pending = Rc::new(Cell::new(false));
    move || {
        if pending.replace(true) {
            return;
        }
        let pending = pending.clone();
        let sender = sender.clone();
        gtk::glib::MainContext::default().spawn_local(async move {
            // A closed receiver means the panel is shutting down
            let _ = sender.send(event()).await;
            pending.set(false);
        });
    }
}

pub(in crate::ui) fn set_search_open(
    search_toggle: &gtk::ToggleButton,
    search_revealer: &gtk::Revealer,
    search_entry: &gtk::SearchEntry,
    search_toggle_guard: &Cell<bool>,
    open: bool,
) {
    // Guarded changes still pass through the signal handler when the toggle changes
    let previous_guard = search_toggle_guard.replace(true);
    search_toggle.set_active(open);
    // Nested callers retain the guard state owned by the outer operation
    search_toggle_guard.set(previous_guard);

    // Apply directly as well because GTK emits no signal when the toggle already matches
    apply_search_open_state(search_revealer, search_entry, open);
}

pub(in crate::ui) fn connect_search_toggle(
    search_toggle: &gtk::ToggleButton,
    search_revealer: &gtk::Revealer,
    search_entry: &gtk::SearchEntry,
    search_toggle_guard: Rc<Cell<bool>>,
) {
    let search_click_gate = RevealGate::new(search_toggle, search_revealer);
    // Programmatic rollback must not be mistaken for a fresh user click
    let search_restore = Rc::new(Cell::new(false));
    let toggled_revealer = search_revealer.clone();
    let toggled_entry = search_entry.clone();

    // A weak reference avoids a signal cycle between the entry and toggle
    let stop_toggle = search_toggle.downgrade();
    let stop_revealer = search_revealer.downgrade();
    let stop_guard = search_toggle_guard.clone();
    search_entry.connect_stop_search(move |entry| {
        let Some(revealer) = stop_revealer.upgrade() else {
            return;
        };
        if let Some(toggle) = stop_toggle.upgrade() {
            set_search_open(&toggle, &revealer, entry, stop_guard.as_ref(), false);
        } else {
            apply_search_open_state(&revealer, entry, false);
        }
    });

    search_toggle.connect_toggled(move |button| {
        if search_restore.replace(false) {
            return;
        }

        let reveal = button.is_active();
        if search_toggle_guard.get() {
            // Programmatic changes must keep every search widget on the same state
            search_click_gate.release(button);
            apply_search_open_state(&toggled_revealer, &toggled_entry, reveal);
            return;
        }

        if !search_click_gate.try_start(button, &toggled_revealer) {
            // The revealer records the last accepted transition target
            let accepted = toggled_revealer.reveals_child();
            if reveal != accepted {
                // Keep the visual toggle synced with the accepted revealer state
                search_restore.set(true);
                button.set_active(accepted);
            }
            return;
        }

        apply_search_open_state(&toggled_revealer, &toggled_entry, reveal);
        if reveal {
            // Selecting existing text makes the next query replace it immediately
            toggled_entry.grab_focus();
            toggled_entry.select_region(0, i32::MAX);
        }
    });
}

fn apply_search_open_state(
    search_revealer: &gtk::Revealer,
    search_entry: &gtk::SearchEntry,
    open: bool,
) {
    search_revealer.set_reveal_child(open);
    if !open && !search_entry.text().is_empty() {
        // Closing search restores the full notification list
        search_entry.set_text("");
    }
}

#[cfg(test)]
#[path = "tests/search.rs"]
mod construction_tests;

#[cfg(test)]
#[path = "tests/search_signals.rs"]
mod signal_tests;
