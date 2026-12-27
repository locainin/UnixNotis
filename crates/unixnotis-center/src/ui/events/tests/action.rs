use gtk::prelude::WidgetExt;
use unixnotis_core::ControlState;

use crate::control::UiEvent;
use crate::ui::test_state::state;

#[gtk::test]
fn failed_action_shows_feedback_and_completed_action_clears_it() {
    let (_config_dir, mut state) = state();
    assert!(!state.panel.action_notice.revealer.get_visible());

    state.handle_event(UiEvent::ActionFailed);

    assert!(state.panel.action_notice.revealer.reveals_child());
    assert!(state.panel.action_notice.revealer.get_visible());
    assert_eq!(
        state.panel.action_notice.label.text(),
        "Could not complete this action. The notification or its app may no longer be available."
    );

    state.handle_event(UiEvent::ActionCompleted);

    assert!(!state.panel.action_notice.revealer.reveals_child());
    assert!(!state.panel.action_notice.revealer.get_visible());
}

#[gtk::test]
fn seed_and_disconnect_clear_stale_action_feedback() {
    let (_config_dir, mut state) = state();

    state.handle_event(UiEvent::ActionFailed);
    state.handle_event(UiEvent::Seed {
        state: ControlState::default(),
        active: Vec::new(),
        history: Vec::new(),
    });
    assert!(!state.panel.action_notice.revealer.reveals_child());

    state.handle_event(UiEvent::ActionFailed);
    state.handle_event(UiEvent::Disconnected);
    assert!(!state.panel.action_notice.revealer.reveals_child());
}
