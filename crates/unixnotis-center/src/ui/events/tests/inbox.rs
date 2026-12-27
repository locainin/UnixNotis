use unixnotis_core::{CloseReason, ControlState};

use crate::control::UiEvent;
use crate::ui::notifications::test_support::notification;
use crate::ui::test_state::state;

#[gtk::test]
fn default_panel_keeps_live_rows_and_removes_closed_rows_without_history() {
    let (_config_dir, mut state) = state();
    let active = notification(1, "Messages");
    let key = active.key();

    // A reconnect may deliver retained history from an older daemon configuration
    state.handle_event(UiEvent::Seed {
        state: ControlState::default(),
        active: vec![active],
        history: vec![notification(2, "Previous message")],
    });
    assert_eq!(
        state.list.total_count(),
        1,
        "only the live row should remain"
    );

    state.handle_event(UiEvent::NotificationClosed(key, CloseReason::ClosedByCall));
    assert_eq!(
        state.list.total_count(),
        0,
        "closed rows must leave the default panel"
    );
}
