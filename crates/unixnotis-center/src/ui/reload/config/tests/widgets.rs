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
fn last_watcher_exit_resumes_polling_without_another_timer() {
    let (sender, receiver) = async_channel::bounded(1);
    let (_config_dir, mut state) = state();
    state.panel_visible = true;
    state.event_tx = sender;
    let mut config = state.config.clone();
    config.widgets.toggles = vec![ToggleWidgetConfig {
        enabled: true,
        kind: Some("reload-watch".to_string()),
        label: "Reload watch".to_string(),
        state_cmd: Some(CommandSpec::direct("printf", ["0"])),
        watch_cmd: Some(CommandSpec::direct("sleep", ["0.2"])),
        ..ToggleWidgetConfig::default()
    }];

    let previous = std::mem::replace(&mut state.config, config);
    state.sync_widget_sections(Some(&previous.widgets));

    let toggles = state.toggles.as_ref().expect("toggle grid should rebuild");
    assert!(!toggles.needs_polling());
    assert!(state.refresh_source.is_none());

    let context = gtk::glib::MainContext::default();
    let stopped = context
        .block_on(async {
            gtk::glib::future_with_timeout(std::time::Duration::from_secs(2), receiver.recv()).await
        })
        .expect("watcher exit must wake the idle scheduler")
        .expect("open UI queue");
    state.handle_event(stopped);
    assert!(state.toggles.as_ref().expect("toggle grid").needs_polling());
    assert!(state.refresh_source.is_some());
    state.stop_refresh_timer();
}

#[gtk::test]
fn explicit_brightness_toggle_is_interactive_and_keeps_other_controls() {
    let (_dir, mut state) = state();
    let mut config = state.config.clone();
    config.widgets.volume.enabled = true;
    config.widgets.brightness.enabled = true;
    config.widgets.brightness.toggle_cmd = None;
    let previous = std::mem::replace(&mut state.config, config.clone());
    state.sync_widget_sections(Some(&previous.widgets));
    let volume = state.volume.as_ref().expect("volume").root.clone();
    let brightness = state.brightness.as_ref().expect("brightness").root.clone();
    assert!(!brightness.first_child().expect("icon").can_target());

    config.widgets.brightness.toggle_cmd = Some(CommandSpec::direct("true", [] as [&str; 0]));
    let previous = std::mem::replace(&mut state.config, config);
    state.sync_widget_sections(Some(&previous.widgets));
    let updated = &state.brightness.as_ref().expect("brightness").root;
    assert!(updated.first_child().expect("toggle action").can_target());
    assert_eq!(state.volume.as_ref().expect("volume").root, volume);
    assert_eq!(volume.next_sibling().as_ref(), Some(updated.upcast_ref()));
    assert!(brightness.parent().is_none());
}

#[gtk::test]
fn section_spacing_and_card_heading_override_density_on_reload() {
    let (_dir, mut state) = state();
    for (text, stack, sliders, label) in [
        ("[panel]\ncards_label = 'Schedule'\n[widgets]\nsection_spacing = 0\nslider_spacing = 17", 0, 17, "Schedule"),
        ("[widgets]\ndensity = 'comfortable'", 8, 10, ""),
    ] {
        let config = unixnotis_core::Config::parse(text).expect("layout");
        state.apply_reloaded_panel(&config);
        let sections = &state.panel.sections;
        assert_eq!(sections.widget_stack.spacing(), stack);
        assert_eq!(sections.quick_controls.spacing(), sliders);
        let header = sections.card_container.first_child().expect("heading").downcast::<gtk::Label>().expect("card label");
        assert_eq!(header.text(), label);
        assert_eq!(header.get_visible(), !label.is_empty());
    }
}

#[gtk::test]
fn unrelated_card_change_keeps_toggle_deadline() {
    let (_config_dir, mut state) = state();
    state.panel_visible = true;
    let previous = state.config.widgets.clone();
    state.config.widgets.toggles.push(ToggleWidgetConfig {
        enabled: true,
        label: "Test".into(),
        state_cmd: Some(CommandSpec::direct("printf", ["1"])),
        ..ToggleWidgetConfig::default()
    });
    state.sync_widget_sections(Some(&previous));
    let last = state.last_slow_refresh.expect("initial read");
    let previous = state.config.widgets.clone();
    state
        .config
        .widgets
        .cards
        .push(unixnotis_core::CardWidgetConfig {
            enabled: true,
            subtitle: Some("Notes".into()),
            ..unixnotis_core::CardWidgetConfig::default()
        });
    state.sync_widget_sections(Some(&previous));
    assert_eq!(state.last_slow_refresh, Some(last));
    state.stop_refresh_timer();
}

fn mixer_config(layout: &str) -> unixnotis_core::Config {
    // Both layouts must keep the same live slider even on hosts without audio tools
    unixnotis_core::Config::parse(&format!(
        "{layout}\n[widgets.volume]\nget_cmd = {{ mode = 'direct', program = 'printf', args = ['50'] }}"
    ))
    .expect("mixer config")
}

#[gtk::test]
fn mixed_rows_return_live_controls_to_their_original_slots() {
    let (_dir, mut state) = state();
    let stock = mixer_config("");
    let mixed = mixer_config(
        r#"
        [widgets]
        rows = [
            [{group="mix", rows=[["brightness"],["volume"]],span=2},"stat.ram"],
            ["media"]
        ]
    "#,
    );
    let apply = |state: &mut crate::ui::UiState, next| {
        state.apply_reloaded_panel(&next);
        let previous = std::mem::replace(&mut state.config, next);
        state.sync_widget_sections(Some(&previous.widgets));
    };
    apply(&mut state, stock.clone());
    let slot = state
        .stats
        .as_ref()
        .expect("stock stats")
        .root()
        .child_at_index(1)
        .expect("second stat slot");
    let ram = slot.child().expect("RAM card");
    let volume = state.volume.as_ref().expect("volume slider").root.clone();
    apply(&mut state, mixed.clone());
    let sections = &state.panel.sections;
    let row = sections
        .widget_stack
        .first_child()
        .expect("first widget row")
        .downcast::<gtk::Grid>()
        .expect("mixed first row");
    let group = row.child_at(0, 0).expect("mixer group");
    assert!(group.has_css_class("unixnotis-layout-mix"));
    assert_eq!(row.child_at(1, 0).expect("second mixer column"), group);
    assert_eq!(row.child_at(2, 0).expect("third column"), ram);
    assert!(volume.is_ancestor(&group));
    assert!(!sections.quick_controls.get_visible());
    assert!(sections.stat_container.get_visible());
    let media_row = row.next_sibling().expect("media row");
    sections.media_container.set_visible(false);
    assert!(!media_row.get_visible());
    sections.media_container.set_visible(true);
    assert!(media_row.get_visible());
    apply(&mut state, mixed);
    assert!(!state.panel.sections.quick_controls.get_visible());
    assert_eq!(
        ram.parent().expect("RAM parent"),
        row.upcast::<gtk::Widget>()
    );
    apply(&mut state, stock);
    assert_eq!(slot.child().expect("restored RAM slot"), ram);
    assert_eq!(
        state
            .panel
            .sections
            .quick_controls
            .first_child()
            .expect("first slider"),
        volume
    );
    assert!(state.panel.sections.quick_controls.get_visible());
    assert_eq!(
        state
            .panel
            .sections
            .media_container
            .parent()
            .expect("restored media parent"),
        state.panel.sections.widget_stack
    );
}

#[gtk::test]
fn narrow_cells_fit_a_side_by_side_mixer() {
    let (_dir, mut state) = state();
    let config = mixer_config(
        "[widgets]\nrows=[['volume','brightness'],['stat.ram','stat.cpu','stat.battery']]",
    );
    let previous = std::mem::replace(&mut state.config, config);
    state.sync_widget_sections(Some(&previous.widgets));
    let minimum = |widget: &gtk::Widget| widget.measure(gtk::Orientation::Horizontal, -1).0;
    assert!(
        minimum(
            state
                .volume
                .as_ref()
                .expect("volume slider")
                .root
                .upcast_ref()
        ) <= 220
    );
    let stats = state
        .panel
        .sections
        .widget_stack
        .first_child()
        .expect("mixer row")
        .next_sibling()
        .expect("stats row");
    assert!(minimum(&stats) <= 440);
    assert!(!state.panel.sections.stat_container.get_visible());
    // The refresh scheduler intentionally skips descendants of a hidden window
    state.panel.window.set_visible(true);
    assert!(state
        .stats
        .as_ref()
        .expect("moved stats")
        .next_refresh_in(std::time::Instant::now())
        .is_some());
}
