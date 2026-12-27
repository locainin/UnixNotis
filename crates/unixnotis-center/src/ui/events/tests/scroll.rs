use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;

use super::super::{
    connect_user_scroll_tracking, reset_notification_scroll, scroll_reset_generation_is_current,
    should_apply_scroll_reset, should_snap_to_top_value, ScrollResetPolicy,
};

#[test]
fn near_top_insertions_snap_to_the_first_row() {
    assert!(should_snap_to_top_value(0.0, 0.0));
    assert!(should_snap_to_top_value(17.5, 0.0));
    assert!(!should_snap_to_top_value(18.1, 0.0));
}

#[test]
fn scroll_threshold_follows_nonzero_adjustment_lower_bound() {
    assert!(should_snap_to_top_value(118.0, 100.0));
    assert!(!should_snap_to_top_value(118.1, 100.0));
}

#[test]
fn stale_scroll_reset_generation_is_rejected() {
    assert!(!scroll_reset_generation_is_current(11, 12));
    assert!(scroll_reset_generation_is_current(12, 12));
}

#[gtk::test]
fn scroll_reset_requires_current_generation_and_near_top_position() {
    let scroller = gtk::ScrolledWindow::new();
    let adjustment = gtk::Adjustment::new(100.0, 100.0, 300.0, 1.0, 10.0, 10.0);
    scroller.set_vadjustment(Some(&adjustment));
    adjustment.set_value(100.0);

    assert!(should_apply_scroll_reset(
        4,
        4,
        2,
        2,
        &scroller,
        ScrollResetPolicy::NearTopOnly,
    ));
    assert!(!should_apply_scroll_reset(
        3,
        4,
        2,
        2,
        &scroller,
        ScrollResetPolicy::NearTopOnly,
    ));

    adjustment.set_value(130.0);
    assert!(!should_apply_scroll_reset(
        4,
        4,
        2,
        2,
        &scroller,
        ScrollResetPolicy::NearTopOnly,
    ));
    assert!(should_apply_scroll_reset(
        4,
        4,
        2,
        2,
        &scroller,
        ScrollResetPolicy::Force,
    ));
}

#[gtk::test]
fn force_scroll_reset_rejects_a_new_user_scroll_generation() {
    let scroller = gtk::ScrolledWindow::new();
    let adjustment = gtk::Adjustment::new(100.0, 100.0, 300.0, 1.0, 10.0, 10.0);
    scroller.set_vadjustment(Some(&adjustment));

    // Adjustment movement alone may come from layout, so only the explicit
    // interaction generation identifies a real user scroll
    assert!(!should_apply_scroll_reset(
        4,
        4,
        3,
        2,
        &scroller,
        ScrollResetPolicy::Force,
    ));
}

#[gtk::test]
fn force_scroll_reset_accepts_layout_adjustment_changes_without_user_input() {
    let scroller = gtk::ScrolledWindow::new();
    let adjustment = gtk::Adjustment::new(130.0, 100.0, 300.0, 1.0, 10.0, 10.0);
    scroller.set_vadjustment(Some(&adjustment));

    assert!(should_apply_scroll_reset(
        4,
        4,
        2,
        2,
        &scroller,
        ScrollResetPolicy::Force,
    ));
}

#[gtk::test]
fn user_scroll_intent_advances_generation_without_counting_adjustment_changes() {
    let scroller = gtk::ScrolledWindow::new();
    let adjustment = scroller.vadjustment();
    let generation = Rc::new(Cell::new(0));
    connect_user_scroll_tracking(&scroller, generation.clone());

    // Allocation and list rebuilds update this value without user intent
    adjustment.set_value(adjustment.lower() + 24.0);
    assert_eq!(generation.get(), 0);

    // The capture-phase key observer sees navigation before GTK applies the binding
    let controllers = scroller.observe_controllers();
    let key_controller = (0..controllers.n_items())
        .filter_map(|index| controllers.item(index))
        .find_map(|controller| {
            let controller = controller.downcast::<gtk::EventControllerKey>().ok()?;
            (controller.name().as_deref() == Some("unixnotis-scroll-navigation"))
                .then_some(controller)
        })
        .expect("scroll tracking should install a navigation key observer");
    key_controller.emit_by_name::<bool>(
        "key-pressed",
        &[&gtk::gdk::Key::a, &0_u32, &gtk::gdk::ModifierType::empty()],
    );
    assert_eq!(generation.get(), 0);
    key_controller.emit_by_name::<bool>(
        "key-pressed",
        &[
            &gtk::gdk::Key::Page_Down,
            &0_u32,
            &gtk::gdk::ModifierType::empty(),
        ],
    );
    assert_eq!(generation.get(), 1);
}

#[gtk::test]
fn pointer_or_touch_drag_advances_generation_without_claiming_the_sequence() {
    let scroller = gtk::ScrolledWindow::new();
    let generation = Rc::new(Cell::new(0));
    connect_user_scroll_tracking(&scroller, generation.clone());

    let controllers = scroller.observe_controllers();
    let drag = (0..controllers.n_items())
        .filter_map(|index| controllers.item(index))
        .find_map(|controller| {
            let controller = controller.downcast::<gtk::GestureDrag>().ok()?;
            (controller.name().as_deref() == Some("unixnotis-scroll-intent")).then_some(controller)
        })
        .expect("scroll tracking should install a pointer and touch drag observer");

    assert_eq!(
        drag.propagation_phase(),
        gtk::PropagationPhase::Capture,
        "touch observer must see the gesture before the scroller's handler"
    );
    assert!(!drag.is_touch_only());
    assert!(!drag.is_exclusive());

    // Emitting drag-begin models movement after the pointer or touch threshold is crossed
    drag.emit_by_name::<()>("drag-begin", &[&0.0_f64, &12.0_f64]);
    assert_eq!(generation.get(), 1);
}

#[gtk::test]
fn deferred_force_reset_is_cancelled_by_navigation_before_adjustment_change() {
    let scroller = gtk::ScrolledWindow::new();
    let adjustment = gtk::Adjustment::new(100.0, 100.0, 300.0, 1.0, 10.0, 10.0);
    scroller.set_vadjustment(Some(&adjustment));
    let rebuild_generation = Rc::new(Cell::new(7));
    let user_generation = Rc::new(Cell::new(3));
    connect_user_scroll_tracking(&scroller, user_generation.clone());

    reset_notification_scroll(
        &scroller,
        rebuild_generation,
        7,
        user_generation,
        3,
        ScrollResetPolicy::Force,
    );

    let controllers = scroller.observe_controllers();
    let key_controller = (0..controllers.n_items())
        .filter_map(|index| controllers.item(index))
        .find_map(|controller| {
            let controller = controller.downcast::<gtk::EventControllerKey>().ok()?;
            (controller.name().as_deref() == Some("unixnotis-scroll-navigation"))
                .then_some(controller)
        })
        .expect("scroll tracking should install a navigation key observer");
    key_controller.emit_by_name::<bool>(
        "key-pressed",
        &[
            &gtk::gdk::Key::Page_Down,
            &0_u32,
            &gtk::gdk::ModifierType::empty(),
        ],
    );
    adjustment.set_value(180.0);

    while gtk::glib::MainContext::default().pending() {
        gtk::glib::MainContext::default().iteration(false);
    }

    assert_eq!(adjustment.value().to_bits(), 180.0_f64.to_bits());
}

#[gtk::test]
fn deferred_force_reset_still_overrides_programmatic_adjustment_change() {
    let scroller = gtk::ScrolledWindow::new();
    let adjustment = gtk::Adjustment::new(100.0, 100.0, 300.0, 1.0, 10.0, 10.0);
    scroller.set_vadjustment(Some(&adjustment));
    let rebuild_generation = Rc::new(Cell::new(7));
    let user_generation = Rc::new(Cell::new(3));

    reset_notification_scroll(
        &scroller,
        rebuild_generation,
        7,
        user_generation,
        3,
        ScrollResetPolicy::Force,
    );
    adjustment.set_value(180.0);

    while gtk::glib::MainContext::default().pending() {
        gtk::glib::MainContext::default().iteration(false);
    }

    assert_eq!(adjustment.value().to_bits(), adjustment.lower().to_bits());
}

#[gtk::test]
fn deferred_scroll_reset_updates_the_adjustment_after_idle() {
    let scroller = gtk::ScrolledWindow::new();
    let adjustment = gtk::Adjustment::new(108.0, 100.0, 300.0, 1.0, 10.0, 10.0);
    scroller.set_vadjustment(Some(&adjustment));
    adjustment.set_value(108.0);
    let generation = Rc::new(Cell::new(7));

    let user_generation = Rc::new(Cell::new(3));
    reset_notification_scroll(
        &scroller,
        generation,
        7,
        user_generation,
        3,
        ScrollResetPolicy::NearTopOnly,
    );
    while gtk::glib::MainContext::default().pending() {
        gtk::glib::MainContext::default().iteration(false);
    }

    assert!((adjustment.value() - adjustment.lower()).abs() < f64::EPSILON);
}

#[gtk::test]
fn changed_search_resets_mapped_results_but_live_arrivals_preserve_reading_position() {
    use crate::control::UiEvent;
    use crate::ui::notifications::test_support::notification;

    let (_config_dir, mut state) = crate::ui::test_state::state();
    let samples = (1..=12)
        .map(|id| {
            let mut sample = notification(id, &format!("Application {id}"));
            sample.summary = if id % 2 == 0 {
                "matching message"
            } else {
                "other message"
            }
            .into();
            sample
        })
        .collect();
    state.list.seed(samples, Vec::new());
    state.list.flush_rebuild();
    state.panel_visible = true;
    state.panel.window.set_default_size(420, 500);
    state.panel.window.set_size_request(420, 500);
    state.panel.window.present();
    wait_for(|| state.panel.window.width() > 0);
    wait_for_frame(state.panel.window.upcast_ref());
    let adjustment = state.panel.sections.scroller.vadjustment();
    assert!(
        adjustment.upper() > adjustment.page_size() + 100.0,
        "fixture must have scrollable results"
    );
    adjustment.set_value(100.0);

    state.panel.header.search.entry.set_text("matching");
    state.handle_event(UiEvent::FilterChanged);
    state.flush_list_rebuild();
    wait_for(|| adjustment.value() <= adjustment.lower() + 1.0);

    // Live arrivals must not undo a deliberate reading position within the results
    adjustment.set_value(100.0);
    let mut incoming = notification(13, "New application");
    incoming.summary = "matching live message".into();
    state.handle_event(UiEvent::ActiveNotification(Box::new(incoming)));
    state.flush_list_rebuild();
    wait_for_frame(state.panel.window.upcast_ref());
    assert!(
        adjustment.value() > adjustment.lower() + 18.0,
        "a live arrival must preserve the reading position"
    );

    state.panel.header.search.entry.set_text("");
    state.handle_event(UiEvent::FilterChanged);
    state.flush_list_rebuild();
    wait_for(|| adjustment.value() <= adjustment.lower() + 1.0);
    state.panel.window.destroy();
}

fn wait_for(condition: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(3);
    let context = glib::MainContext::default();
    while !condition() && Instant::now() < deadline {
        while context.pending() {
            context.iteration(false);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(condition(), "GTK action should finish before the deadline");
}

fn wait_for_frame(window: &gtk::Window) {
    // Wait for a fresh frame so captures include the latest row or theme changes
    let painted = std::rc::Rc::new(std::cell::Cell::new(false));
    let frame_clock = window.frame_clock().expect("mapped window frame clock");
    let painted_signal = std::rc::Rc::clone(&painted);
    let signal = frame_clock.connect_after_paint(move |_| painted_signal.set(true));
    window.queue_draw();
    wait_for(|| painted.get());
    frame_clock.disconnect(signal);
}

#[gtk::test]
fn replayed_signal_keeps_the_hidden_panels_reading_position() {
    use crate::control::UiEvent;
    use crate::ui::notifications::test_support::notification;

    let (_config_dir, mut state) = crate::ui::test_state::state();
    let message = notification(1, "Chat");
    state.list.seed(vec![message.clone()], vec![]);
    state.panel_visible = false;
    state.notifications_changed_while_hidden = false;

    state.handle_event(UiEvent::ActiveNotification(Box::new(message.clone())));
    assert!(!state.notifications_changed_while_hidden);
    state.handle_event(UiEvent::NotificationClosed(
        notification(2, "Mail").key(),
        unixnotis_core::CloseReason::Expired,
    ));
    assert!(!state.notifications_changed_while_hidden);
    state.handle_event(UiEvent::NotificationClosed(
        message.key(),
        unixnotis_core::CloseReason::Expired,
    ));
    assert!(state.notifications_changed_while_hidden);
}

#[gtk::test]
fn hidden_replacements_wait_for_one_refresh() {
    use crate::control::UiEvent;
    use crate::ui::notifications::test_support::notification;

    let (_config_dir, mut state) = crate::ui::test_state::state();
    let mut message = notification(1, "Chat");
    state.list.seed(vec![message.clone()], vec![]);
    state.list.flush_rebuild();
    state.panel_visible = false;
    for generation in 2..=4 {
        message.generation = generation;
        message.summary = format!("Update {generation}");
        state.handle_event(UiEvent::ActiveNotification(Box::new(message.clone())));
        assert!(
            state.list_needs_rebuild(),
            "hidden cards must wait for the next open"
        );
    }
    state.list.flush_rebuild();
    assert!(!state.list_needs_rebuild());
    assert!(state
        .list
        .mark_closed(message.key(), unixnotis_core::CloseReason::Expired));
}
