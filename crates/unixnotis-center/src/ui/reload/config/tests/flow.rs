use std::fs;

use gtk::prelude::*;
use unixnotis_core::{
    CardWidgetConfig, EmptyStateAlignment, Margins, StatWidgetConfig, ToggleWidgetConfig,
};

use super::super::outcome::ConfigReloadOutcome;
use super::support::{state, write_config};

#[gtk::test]
fn reload_config_applies_valid_file_and_rejects_malformed_replacement() {
    let (_config_dir, mut state) = state();
    let mut reloaded = state.config.clone();
    reloaded.panel.title = "Reloaded from disk".to_string();
    reloaded.panel.footer_label = "Ready".to_string();
    reloaded.panel.empty_alignment = EmptyStateAlignment::Auto;
    reloaded.panel.empty_offset_top = 44;
    reloaded.panel.respect_work_area = false;
    reloaded.theme.base_css = "reloaded-base.css".to_string();
    reloaded.widgets.toggles = vec![ToggleWidgetConfig {
        enabled: true,
        kind: Some("test-toggle".to_string()),
        label: "Test Toggle".to_string(),
        ..ToggleWidgetConfig::default()
    }];
    write_config(&state.config_path, &reloaded);
    state.work_area = Some(Margins {
        top: 1,
        right: 2,
        bottom: 3,
        left: 4,
    });

    let outcome = state.reload_config();

    assert!(matches!(outcome, ConfigReloadOutcome::Applied { .. }));
    assert_eq!(state.config.panel.title, "Reloaded from disk");
    assert_eq!(state.panel.header.title.text(), "Reloaded from disk");
    assert_eq!(state.panel.sections.footer.text(), "Ready");
    assert!(state.panel.sections.footer.get_visible());
    assert!(state.toggles.is_some());
    assert!(state
        .panel
        .sections
        .toggle_container
        .first_child()
        .is_some());
    assert_eq!(state.list.empty_overlay.valign(), gtk::Align::Start);
    assert_eq!(state.list.empty_overlay.margin_top(), 44);
    assert!(state.work_area.is_none());
    assert_eq!(
        state.css.theme_paths().base_css,
        state
            .config_path
            .parent()
            .expect("config path should have a parent")
            .join("reloaded-base.css")
    );

    state.set_widgets_collapsed(true);
    state.apply_list_config_after_reload();
    assert_eq!(state.list.empty_overlay.valign(), gtk::Align::Center);
    assert_eq!(state.list.empty_overlay.margin_top(), 0);

    fs::write(&state.config_path, "[panel\ntitle = broken")
        .expect("malformed config should be written");
    let outcome = state.reload_config();
    assert!(matches!(outcome, ConfigReloadOutcome::Rejected { .. }));
    assert_eq!(state.config.panel.title, "Reloaded from disk");
    assert_eq!(state.panel.header.title.text(), "Reloaded from disk");
    assert!(state.panel.reload_notice.revealer.reveals_child());
    assert!(state
        .panel
        .reload_notice
        .label
        .text()
        .contains("previous configuration is still active"));
    assert!(!state
        .panel
        .reload_notice
        .label
        .text()
        .contains("title = broken"));
}

#[gtk::test]
fn enabling_media_without_a_runtime_handle_keeps_the_empty_section_hidden() {
    let (_config_dir, mut state) = state();
    assert!(state.media_handle.is_none());
    assert!(!state.panel.sections.media_container.get_visible());

    let mut config = state.config.clone();
    config.media.enabled = true;

    state.apply_media_config(&config);

    assert!(state.media.is_none());
    assert!(!state.panel.sections.media_container.get_visible());
}

#[gtk::test]
fn live_panel_defaults_change_only_when_the_setting_changes() {
    let (_config_dir, mut state) = state();
    fs::write(
        &state.config_path,
        "[panel]\nwidgets_collapsed = true\ncount_visible = false\nsearch_visible = true",
    )
    .expect("write initial panel defaults");
    assert!(matches!(
        state.reload_config(),
        ConfigReloadOutcome::Applied { .. }
    ));
    assert!(state.panel.header.actions.focus_toggle.is_active());
    assert!(!state.panel.sections.widget_revealer.reveals_child());
    assert!(!state.panel.header.count.get_visible());
    state.set_widgets_collapsed(false);
    let mut config = state.config.clone();
    config.panel.title = "Changed".into();
    write_config(&state.config_path, &config);
    assert!(matches!(
        state.reload_config(),
        ConfigReloadOutcome::Applied { .. }
    ));
    assert!(state.panel.sections.widget_revealer.reveals_child());
    fs::write(&state.config_path, "[panel]\nsearch_visible = false")
        .expect("write changed search preference");
    assert!(matches!(
        state.reload_config(),
        ConfigReloadOutcome::Applied { .. }
    ));
    assert!(!state.panel.header.actions.search_toggle.is_active());
    assert!(state.panel.header.count.get_visible());
}

#[gtk::test]
fn disabling_activity_resets_a_hidden_time_filter_and_refreshes_visible_totals() {
    let (_config_dir, mut state) = state();
    state.panel_visible = true;
    state.config.panel.activity_strip = true;
    state.list.seed(
        vec![crate::ui::notifications::test_support::notification(
            1, "Chat",
        )],
        vec![],
    );
    state.handle_event(crate::control::UiEvent::TimeSlice(Some(10..30)));
    assert_eq!(state.panel.header.count.text(), "0 / 1");
    fs::write(&state.config_path, "[panel]\nactivity_strip = false")
        .expect("disable activity strip");
    assert!(matches!(
        state.reload_config(),
        ConfigReloadOutcome::Applied { .. }
    ));
    assert_eq!(state.panel.header.count.text(), "1");
    assert!(!state.list.notification_counts().filter_active);
}

#[gtk::test]
fn grid_spacing_reloads_for_every_widget_kind() {
    let (_config_dir, mut state) = state();
    let mut config = state.config.clone();
    // Use command-free cells to keep the reload independent of host programs
    config.widgets.toggles.push(ToggleWidgetConfig {
        enabled: true,
        ..ToggleWidgetConfig::default()
    });
    config.widgets.stats.push(StatWidgetConfig {
        enabled: true,
        ..StatWidgetConfig::default()
    });
    config.widgets.cards.push(CardWidgetConfig {
        enabled: true,
        ..CardWidgetConfig::default()
    });
    let mut previous = None;
    for spacing in [13, 0] {
        config.widgets.stat_columns = if spacing == 0 { 2 } else { 4 };
        config.widgets.grid_spacing = spacing;
        write_config(&state.config_path, &config);
        assert!(matches!(
            state.reload_config(),
            ConfigReloadOutcome::Applied { .. }
        ));
        for grid in [
            state.toggles.as_ref().expect("toggle grid").root(),
            state.stats.as_ref().expect("stat grid").root(),
            state.cards.as_ref().expect("card grid").root(),
        ] {
            assert_eq!(grid.column_spacing(), spacing);
            assert_eq!(grid.row_spacing(), spacing);
        }
        let stats = state.stats.as_ref().expect("stats");
        assert_eq!(
            stats.root().max_children_per_line(),
            u32::try_from(config.widgets.stat_columns).expect("column count")
        );
        let current = stats.root().clone();
        if let Some(old) = previous.replace(current.clone()) {
            assert_eq!(current, old, "layout edits should preserve existing cells");
        }
    }
}

#[gtk::test]
fn fit_content_reserves_space_for_reloaded_widgets() {
    let (_dir, mut state) = state();
    state.panel_visible = true;
    let mut config = state.config.clone();
    config.panel.fit_content = true;
    config.panel.height_override = Some(640);
    config.panel.respect_work_area = false;
    config.panel.reduced_motion = true;
    let mut reload = |config: &unixnotis_core::Config| {
        write_config(&state.config_path, config);
        assert!(matches!(
            state.reload_config(),
            ConfigReloadOutcome::Applied { .. }
        ));
        state.panel.sections.scroller.max_content_height()
    };

    let empty = reload(&config);
    config.widgets.cards.push(CardWidgetConfig {
        enabled: true,
        subtitle: Some("Notes".into()),
        ..CardWidgetConfig::default()
    });
    let with_card = reload(&config);
    assert!(
        with_card < empty,
        "feed budget stayed at {with_card} of {empty}"
    );
    config.widgets.cards.clear();
    assert_eq!(reload(&config), empty);
}

#[gtk::test]
fn live_heading_and_actions_reload_without_widget_polling() {
    let (_dir, mut state) = state();
    state.panel_visible = true;
    let mut config = state.config.clone();
    config.panel.clock = true;
    config.panel.title = "%H:%M".into();
    config.panel.subtitle = "Local 100%%".into();
    config.panel.actions_in_header = true;
    config.widgets.refresh_interval_ms = 0;
    config.widgets.refresh_interval_slow_ms = 0;
    write_config(&state.config_path, &config);
    assert!(matches!(
        state.reload_config(),
        ConfigReloadOutcome::Applied { .. }
    ));
    let header = &state.panel.header;
    assert!(jiff::civil::Time::strptime("%H:%M", header.title.text().as_str()).is_ok());
    assert_eq!(header.subtitle.text(), "Local 100%");
    assert_eq!(
        header.action_row.parent(),
        Some(header.top.clone().upcast())
    );
    assert!(state.refresh_source.is_some());

    config.panel.clock = false;
    config.panel.title = "100%".into();
    config.panel.subtitle.clear();
    config.panel.actions_in_header = false;
    write_config(&state.config_path, &config);
    state.reload_config();
    let header = &state.panel.header;
    assert_eq!(header.title.text(), "100%");
    assert!(!header.subtitle.get_visible());
    assert_eq!(
        header.action_row.parent(),
        Some(header.root.clone().upcast())
    );
    assert!(state.refresh_source.is_none());
}

#[gtk::test]
fn policy_only_reload_preserves_deadlines_work_area_and_css() {
    let (_dir, mut state) = state();
    state.panel_visible = true;
    let mut config = state.config.clone();
    config.panel.clock = true;
    config.panel.title = "%H:%M".into();
    write_config(&state.config_path, &config);
    state.reload_config();
    let deadline = state.clock_due.expect("visible clock");
    let reserved = Margins {
        top: 39,
        ..Margins::default()
    };
    state.work_area = Some(reserved);
    let mut policy = state.config.clone();
    policy.popups.default_timeout_ms = 1750;
    policy.sound.enabled = !policy.sound.enabled;
    write_config(&state.config_path, &policy);

    let ConfigReloadOutcome::Applied { css, .. } = state.reload_config() else {
        panic!("valid policy should reload");
    };
    assert_eq!(state.config.popups.default_timeout_ms, 1750);
    assert_eq!(state.work_area, Some(reserved));
    assert_eq!(state.clock_due, Some(deadline));
    assert!(css.layers.is_empty(), "policy should not parse stylesheets");
    state.stop_refresh_timer();
}

#[gtk::test]
fn config_save_keeps_css_warning_until_stylesheet_event() {
    let (_dir, mut state) = state();
    let paths = state.css.theme_paths().clone();
    assert!(state.reload_css().read_failures().count() > 0);
    let mut config = state.config.clone();
    config.panel.footer_label = "Saved".into();
    write_config(&state.config_path, &config);
    for path in [
        paths.base_css,
        paths.panel_css,
        paths.widgets_css,
        paths.media_css,
    ] {
        fs::write(path, "/* fixed */").expect("restore CSS");
    }

    state.reload_config();
    assert_eq!(state.panel.sections.footer.text(), "Saved");
    assert!(state.panel.reload_notice.revealer.reveals_child());
    assert_eq!(state.reload_css().read_failures().count(), 0);
    assert!(!state.panel.reload_notice.revealer.reveals_child());
}

#[gtk::test]
fn title_edits_preserve_dnd_choices_until_the_menu_changes() {
    let (_dir, mut state) = state();
    let menu = state
        .panel
        .header
        .actions
        .dnd_toggle
        .last_child()
        .and_downcast::<gtk::Popover>()
        .expect("DND menu");
    let choices = menu.child().expect("choices");
    let close = state.panel.header.actions.close_button.clone();
    let original = close.child().expect("button contents");
    let mut config = state.config.clone();
    config.panel.title = "New title".into();
    write_config(&state.config_path, &config);
    state.reload_config();
    assert_eq!(menu.child().as_ref(), Some(&choices));
    assert_eq!(close.child().as_ref(), Some(&original));

    config.panel.dnd_menu_choices.remove(0);
    config.panel.close_action.tooltip = "Dismiss this panel".into();
    write_config(&state.config_path, &config);
    state.reload_config();
    assert_ne!(menu.child().as_ref(), Some(&choices));
    assert_eq!(close.tooltip_text().as_deref(), Some("Dismiss this panel"));
}

#[gtk::test]
fn fitted_feed_tracks_widget_and_search_reveals() {
    use crate::control::UiEvent;
    let (_dir, mut state) = state();
    state.panel_visible = true;
    let mut config = state.config.clone();
    config.panel.fit_content = true;
    config.panel.height_override = Some(640);
    config.panel.respect_work_area = false;
    config.panel.reduced_motion = true;
    config.panel.widgets_collapsed = true;
    config.panel.search_visible = false;
    config.widgets.cards.push(CardWidgetConfig {
        enabled: true,
        subtitle: Some("Notes".into()),
        ..CardWidgetConfig::default()
    });
    write_config(&state.config_path, &config);
    assert!(matches!(
        state.reload_config(),
        ConfigReloadOutcome::Applied { .. }
    ));
    let scroller = state.panel.sections.scroller.clone();
    let (tx, rx) = async_channel::bounded(2);
    crate::ui::panel::header::search::connect_panel_reveals(
        &state.panel.sections.widget_revealer,
        &state.panel.header.search.revealer,
        tx,
    );
    let next = || {
        let context = gtk::glib::MainContext::default();
        while context.pending() {
            context.iteration(false);
        }
        rx.try_recv().expect("completed reveal")
    };
    let collapsed = scroller.max_content_height();
    state.panel.header.actions.focus_toggle.set_active(false);
    state.handle_event(UiEvent::WidgetsToggled);
    state.handle_event(next());
    let expanded = scroller.max_content_height();
    assert!(
        expanded < collapsed,
        "widget row must reduce the feed limit"
    );
    state.panel.header.actions.search_toggle.set_active(true);
    state.handle_event(next());
    assert!(scroller.max_content_height() < expanded);
    state.panel.header.actions.search_toggle.set_active(false);
    state.handle_event(next());
    assert_eq!(scroller.max_content_height(), expanded);
}
