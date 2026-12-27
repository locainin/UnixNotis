use unixnotis_core::{
    render_default_config_toml, Config, ControlState, NotificationImage, NotificationView,
    PopupGateState,
};

use super::super::events::apply_popup_gate;
use crate::dbus::UiEvent;
use crate::ui::support::{popup_root, popup_state};

#[test]
fn popup_gate_update_changes_policy_without_replacing_runtime_counts() {
    let mut state = ControlState {
        dnd_enabled: false,
        dnd_expires_at: 0,
        inhibited: false,
        history_count: 42,
        inhibitor_count: 3,
    };

    apply_popup_gate(
        &mut state,
        PopupGateState {
            dnd_enabled: true,
            inhibited: true,
        },
    );

    assert!(state.dnd_enabled);
    assert!(state.inhibited);
    assert_eq!(state.history_count, 42);
    assert_eq!(state.inhibitor_count, 3);
}

#[test]
fn popup_gate_update_can_restore_normal_popup_policy() {
    let mut state = ControlState {
        dnd_enabled: true,
        inhibited: true,
        ..ControlState::default()
    };

    apply_popup_gate(
        &mut state,
        PopupGateState {
            dnd_enabled: false,
            inhibited: false,
        },
    );

    assert!(!state.dnd_enabled);
    assert!(!state.inhibited);
}

#[gtk::test]
fn config_reload_disabling_hover_pause_resumes_an_existing_timer() {
    let config_root = tempfile::tempdir().expect("create popup config fixture");
    let config_path = config_root.path().join("config.toml");
    let mut initial = Config::default();
    initial.popups.max_visible = 1;
    let mut reloaded = initial.clone();
    reloaded.popups.pause_on_hover = false;
    let rendered = render_default_config_toml(&reloaded).expect("render popup config fixture");
    std::fs::write(&config_path, rendered).expect("write popup config fixture");
    let (mut state, _rx) = popup_state("org.unixnotis.PopupHoverReloadEvent", initial);
    state.config_path = config_path;
    let (event_tx, _event_rx) = async_channel::bounded(4);
    state.set_popup_event_sender(event_tx);
    let notification = hover_notification();
    state.add_popup(notification.clone());
    state.handle_event(UiEvent::PopupHoverChanged(notification.key(), true));
    assert!(state.popups[&notification.id].hide_timer_is_paused());

    state.handle_event(UiEvent::ConfigReload(
        unixnotis_ui::css::PendingReload::default(),
    ));

    assert!(!state.config.popups.pause_on_hover);
    assert!(!state.popups[&notification.id].hide_timer_is_paused());
    state.remove_popup_if_generation(notification.key());
}

fn hover_notification() -> NotificationView {
    NotificationView {
        id: 41,
        generation: 1,
        app_name: "Example".to_string(),
        attribution: unixnotis_core::NotificationAttribution::default(),
        summary: "Reload hover policy".to_string(),
        body: "Body".to_string(),
        actions: Vec::new(),
        inline_reply: unixnotis_core::InlineReply::default(),
        inline_reply_policy: unixnotis_core::InlineReplyPolicy::Deny,
        urgency: 1,
        category: String::new(),
        is_transient: false,
        received_at_unix_seconds: 0,
        image: NotificationImage::default(),
        card: unixnotis_core::NotificationCard::default(),
        popup_decision: unixnotis_core::PopupDecisionRecord::default(),
        popup_hide_after_ms: 5_000,
    }
}

#[gtk::test]
fn smaller_visible_limit_skips_rebuilding_rows_leaving_the_stack() {
    let (mut state, mut rx) = popup_state("org.unixnotis.PopupLimitReload", Config::default());
    let folder = tempfile::tempdir().expect("temporary config directory");
    state.config_path = folder.path().join("config.toml");
    let mut first = hover_notification();
    let first_key = first.key();
    state.add_popup(first.clone());
    first.id = 42;
    state.add_popup(first);
    let original = popup_root(&state, 42);
    while rx.try_recv().is_ok() {}

    std::fs::write(
        &state.config_path,
        "[popups]\nmax_visible = 1\ntitle_lines = 1",
    )
    .expect("write config");
    state.handle_event(UiEvent::ConfigReload(
        unixnotis_ui::css::PendingReload::default(),
    ));
    assert_eq!(state.visible_popups, [42]);
    assert_ne!(popup_root(&state, 42), original);
    assert!(!state.popups[&first_key.id].is_materialized());
    while let Ok(command) = rx.try_recv() {
        assert!(!matches!(command, crate::dbus::UiCommand::Materialized(key) if key == first_key));
    }
}

#[gtk::test]
fn policy_edits_preserve_popup_window_geometry() {
    use gtk::prelude::*;

    let folder = tempfile::tempdir().expect("temporary config directory");
    let (mut state, _rx) = popup_state("org.unixnotis.PopupPolicyReload", Config::default());
    state.config_path = folder.path().join("config.toml");
    state.popup_window.set_default_size(313, -1);
    std::fs::write(&state.config_path, "[popups]\ndefault_timeout_ms = 1200").expect("config");
    state.handle_event(UiEvent::ConfigReload(Default::default()));
    assert_eq!(state.config.popups.default_timeout_ms, 1200);
    assert_eq!(state.popup_window.default_width(), 313);
    std::fs::write(&state.config_path, "[popups]\nwidth = 270").expect("new width");
    state.handle_event(UiEvent::ConfigReload(Default::default()));
    assert_ne!(state.popup_window.default_width(), 313);
}

#[gtk::test]
fn layout_reload_updates_visible_cards_without_changing_generation() {
    use gtk::prelude::*;
    let folder = tempfile::tempdir().expect("temporary config");
    let (mut state, _rx) = popup_state("org.unixnotis.PopupSpacingReload", Config::default());
    state.config_path = folder.path().join("config.toml");
    let item = hover_notification();
    let key = item.key();
    state.add_popup(item);
    let previous = popup_root(&state, key.id);
    std::fs::write(
        &state.config_path,
        "[popups]\ntext_spacing=9\nthumbnail_size=48",
    )
    .expect("save");
    state.handle_event(UiEvent::ConfigReload(Default::default()));
    assert_eq!(state.popups[&key.id].notification.key(), key);
    let root = popup_root(&state, key.id);
    assert_ne!(root, previous);
    assert!(root.is_visible());
}
