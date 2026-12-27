use super::{connect_close_action, connect_hover_events};
use crate::dbus::UiCommand;
use crate::dbus::UiEvent;
use crate::support::notification;
use gtk::prelude::*;
use unixnotis_core::PopupTransition;

#[gtk::test]
fn popup_transition_uses_configured_type_and_duration() {
    let revealer = gtk::Revealer::new();

    super::configure_popup_transition(&revealer, false, PopupTransition::SlideDown, 320);

    assert_eq!(
        revealer.transition_type(),
        gtk::RevealerTransitionType::SlideDown
    );
    assert_eq!(revealer.transition_duration(), 320);
}

#[gtk::test]
fn reduced_motion_and_none_transition_disable_popup_animation() {
    let revealer = gtk::Revealer::new();

    super::configure_popup_transition(&revealer, true, PopupTransition::SlideDown, 320);
    assert_eq!(
        revealer.transition_type(),
        gtk::RevealerTransitionType::None
    );
    assert_eq!(revealer.transition_duration(), 0);

    super::configure_popup_transition(&revealer, false, PopupTransition::None, 320);
    assert_eq!(
        revealer.transition_type(),
        gtk::RevealerTransitionType::None
    );
    assert_eq!(revealer.transition_duration(), 0);
}

#[gtk::test]
fn close_button_dispatches_only_the_notification_dismissal() {
    let close = gtk::Button::new();
    let (command_tx, mut command_rx) = tokio::sync::mpsc::channel(1);
    let notification = notification();
    connect_close_action(
        &close,
        std::rc::Rc::new(std::cell::Cell::new(notification.key())),
        &command_tx,
    );

    close.emit_clicked();

    match command_rx.try_recv().expect("queued dismiss command") {
        UiCommand::Dismiss(key) => assert_eq!(key, notification.key()),
        command => panic!("unexpected command: {command:?}"),
    }
}

#[gtk::test]
fn card_level_motion_controller_emits_generation_keyed_hover_state() {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let notification = notification();
    let (event_tx, event_rx) = async_channel::bounded(2);
    connect_hover_events(
        &root,
        std::rc::Rc::new(std::cell::Cell::new(notification.key())),
        &event_tx,
    );

    let controllers = root.observe_controllers();
    assert_eq!(controllers.n_items(), 1);
    let motion = controllers
        .item(0)
        .and_downcast::<gtk::EventControllerMotion>()
        .expect("card controller should handle pointer motion");
    motion.emit_by_name::<()>("enter", &[&0.0_f64, &0.0_f64]);
    while gtk::glib::MainContext::default().pending() {
        gtk::glib::MainContext::default().iteration(false);
    }

    assert!(matches!(
        event_rx.try_recv().expect("pointer enter event"),
        UiEvent::PopupHoverChanged(key, true) if key == notification.key()
    ));

    motion.emit_by_name::<()>("leave", &[]);
    while gtk::glib::MainContext::default().pending() {
        gtk::glib::MainContext::default().iteration(false);
    }
    assert!(matches!(
        event_rx.try_recv().expect("pointer leave event"),
        UiEvent::PopupHoverChanged(key, false) if key == notification.key()
    ));
}

#[gtk::test]
fn saturated_hover_queue_coalesces_to_one_final_pointer_state() {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let notification = notification();
    let (event_tx, event_rx) = async_channel::bounded(1);
    event_tx
        .try_send(UiEvent::Disconnected)
        .expect("prefill hover event queue");
    connect_hover_events(
        &root,
        std::rc::Rc::new(std::cell::Cell::new(notification.key())),
        &event_tx,
    );
    let motion = root
        .observe_controllers()
        .item(0)
        .and_downcast::<gtk::EventControllerMotion>()
        .expect("card controller should handle pointer motion");

    for _ in 0..64 {
        motion.emit_by_name::<()>("enter", &[&0.0_f64, &0.0_f64]);
        motion.emit_by_name::<()>("leave", &[]);
    }
    while gtk::glib::MainContext::default().pending() {
        gtk::glib::MainContext::default().iteration(false);
    }
    assert!(matches!(
        event_rx.try_recv().expect("prefilled event"),
        UiEvent::Disconnected
    ));
    while gtk::glib::MainContext::default().pending() {
        gtk::glib::MainContext::default().iteration(false);
    }

    assert!(matches!(
        event_rx.try_recv().expect("coalesced final hover state"),
        UiEvent::PopupHoverChanged(key, false) if key == notification.key()
    ));
    while gtk::glib::MainContext::default().pending() {
        gtk::glib::MainContext::default().iteration(false);
    }
    assert!(
        event_rx.try_recv().is_err(),
        "coalescing must not leave more pointer sends waiting"
    );
}

#[gtk::test]
fn directional_popup_transitions_respect_reduced_motion() {
    use gtk::RevealerTransitionType as Transition;
    let revealer = gtk::Revealer::new();
    for (name, kind) in [
        ("slide_up", Transition::SlideUp),
        ("slide_left", Transition::SlideLeft),
        ("slide_right", Transition::SlideRight),
    ] {
        let config = unixnotis_core::Config::parse(&format!("[popups]\ntransition = '{name}'"))
            .expect("parse transition");
        super::configure_popup_transition(&revealer, false, config.popups.transition, 125);
        assert_eq!(revealer.transition_type(), kind);
        assert_eq!(revealer.transition_duration(), 125);
        super::configure_popup_transition(&revealer, true, config.popups.transition, 125);
        assert_eq!(revealer.transition_type(), Transition::None);
    }
}
