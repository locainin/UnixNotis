use crate::ui::notifications::NotificationCounts;

use super::{format_counts, PanelConfig};

#[test]
fn count_text_shows_total_when_search_is_inactive() {
    let counts = NotificationCounts {
        matching: 42,
        total: 42,
        has_critical: false,
        filter_active: false,
    };

    assert_eq!(format_counts(&PanelConfig::default(), counts), "42");
}

#[test]
fn count_text_shows_matches_over_total_during_search() {
    let matches = NotificationCounts {
        matching: 3,
        total: 42,
        has_critical: false,
        filter_active: true,
    };
    let no_matches = NotificationCounts {
        matching: 0,
        total: 42,
        has_critical: false,
        filter_active: true,
    };

    let panel = PanelConfig::default();
    assert_eq!(format_counts(&panel, matches), "3 / 42");
    assert_eq!(format_counts(&panel, no_matches), "0 / 42");
}

#[gtk::test]
fn dnd_styling_follows_confirmed_state_even_while_closed() {
    use gtk::prelude::*;
    let (_dir, mut state) = crate::ui::test_state::state();
    for dnd_enabled in [true, false] {
        state.update_state(unixnotis_core::ControlState {
            dnd_enabled,
            ..Default::default()
        });
        assert_eq!(state.panel.root.has_css_class("unixnotis-dnd"), dnd_enabled);
    }
}

#[gtk::test]
fn panel_hooks_follow_filtered_notifications_without_a_count_label() {
    use crate::control::UiEvent;
    use crate::ui::notifications::test_support::notification;
    use gtk::prelude::*;

    let (_dir, mut state) = crate::ui::test_state::state();
    let root = state.panel.root.clone();
    state.config.panel.count_visible = false;
    assert!(root.has_css_class("unixnotis-panel-empty"));

    let mut alert = notification(1, "Mail");
    alert.urgency = unixnotis_core::Urgency::Critical as u8;
    state.handle_event(UiEvent::ActiveNotification(Box::new(alert.clone())));
    state.apply_panel_request(unixnotis_core::PanelRequest::open());
    assert!(root.has_css_class("unixnotis-has-critical"));
    assert!(!root.has_css_class("unixnotis-panel-empty"));

    state.panel.header.search.entry.set_text("missing");
    state.handle_event(UiEvent::FilterChanged);
    assert!(root.has_css_class("unixnotis-panel-empty"));
    assert!(!root.has_css_class("unixnotis-has-critical"));
    // Closing clears filters, and reopening restores classes from the unfiltered list
    state.apply_panel_request(unixnotis_core::PanelRequest::close());
    state.apply_panel_request(unixnotis_core::PanelRequest::open());
    assert!(root.has_css_class("unixnotis-has-critical"));

    // A replacement can change urgency without changing the header count
    alert.generation += 1;
    alert.urgency = unixnotis_core::Urgency::Normal as u8;
    state.handle_event(UiEvent::ActiveNotification(Box::new(alert)));
    assert!(!root.has_css_class("unixnotis-has-critical"));
    assert!(!root.has_css_class("unixnotis-panel-empty"));
    state.handle_event(UiEvent::Disconnected);
    assert!(root.has_css_class("unixnotis-panel-empty"));
}

#[gtk::test]
fn panel_hooks_follow_keyboard_focus_within() {
    use gtk::prelude::*;
    let (_dir, state) = crate::ui::test_state::state();
    let root = &state.panel.root;
    root.set_state_flags(gtk::StateFlags::FOCUS_WITHIN, false);
    assert!(root.has_css_class("unixnotis-focused"));
    root.unset_state_flags(gtk::StateFlags::FOCUS_WITHIN);
    assert!(!root.has_css_class("unixnotis-focused"));
}

#[gtk::test]
fn count_formats_reload_without_changing_notifications() {
    use crate::control::UiEvent;
    use crate::ui::notifications::test_support::notification;
    use gtk::prelude::*;

    let (_dir, mut state) = crate::ui::test_state::state();
    state.handle_event(UiEvent::ActiveNotification(Box::new(notification(
        1, "Mail",
    ))));
    state.apply_panel_request(unixnotis_core::PanelRequest::open());
    assert_eq!(state.panel.header.count.text(), "1");
    let mut config = state.config.clone();
    config.panel.count_format = "Inbox · {total}".into();
    config.panel.filtered_count_format = "{matching} of {total}".into();
    std::fs::write(
        &state.config_path,
        toml::to_string(&config).expect("serialize panel settings"),
    )
    .expect("write panel config");
    assert!(matches!(
        state.reload_config(),
        crate::ui::reload::ConfigReloadOutcome::Applied { .. }
    ));
    assert_eq!(state.panel.header.count.text(), "Inbox · 1");

    state.panel.header.search.entry.set_text("missing");
    state.handle_event(UiEvent::FilterChanged);
    assert_eq!(state.panel.header.count.text(), "0 of 1");
}
