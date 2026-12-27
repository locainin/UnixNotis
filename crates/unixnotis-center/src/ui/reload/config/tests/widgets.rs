use gtk::prelude::*;
use unixnotis_core::{CommandSpec, EmptyStateAlignment, ToggleWidgetConfig};

use super::support::state;

#[gtk::test]
fn reloaded_list_applies_explicit_empty_alignment() {
    let (_config_dir, mut state) = state();
    let mut config = state.config.clone();
    config.panel.empty_text = "Nothing pending".to_string();
    config.panel.no_matching_text = "Nothing found".to_string();
    config.panel.empty_alignment = EmptyStateAlignment::End;
    config.panel.empty_offset_top = 44;

    state.config = config;
    state.apply_list_config_after_reload();

    assert_eq!(state.list.empty_text, "Nothing pending");
    assert_eq!(state.list.no_matching_text, "Nothing found");
    assert_eq!(state.list.empty_overlay.valign(), gtk::Align::End);
    assert_eq!(state.list.empty_overlay.margin_top(), 0);
}

#[gtk::test]
fn widget_rebuild_starts_configured_watches_when_panel_is_open() {
    let (_config_dir, mut state) = state();
    state.panel_visible = true;
    let mut config = state.config.clone();
    config.widgets.toggles = vec![ToggleWidgetConfig {
        enabled: true,
        kind: Some("reload-watch".to_string()),
        label: "Reload watch".to_string(),
        state_cmd: Some(CommandSpec::direct("printf", ["0"])),
        watch_cmd: Some(CommandSpec::direct("sleep", ["2"])),
        ..ToggleWidgetConfig::default()
    }];

    state.apply_widget_sections_after_reload(&config, true);

    let toggles = state.toggles.as_ref().expect("toggle grid should rebuild");
    assert!(!toggles.needs_polling());
}
