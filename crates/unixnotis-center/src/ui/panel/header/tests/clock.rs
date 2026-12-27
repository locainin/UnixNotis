use super::*;

#[test]
fn clock_deadlines_align_with_the_next_display_boundary() {
    let mut panel = PanelConfig {
        title: "%H:%M".into(),
        ..PanelConfig::default()
    };
    assert_eq!(tick_delay(&panel, 58_750), Duration::from_millis(1250));
    panel.subtitle = "%%S".into();
    assert_eq!(tick_delay(&panel, 60_000), Duration::from_mins(1));
    panel.subtitle = "%T".into();
    assert_eq!(tick_delay(&panel, 58_750), Duration::from_millis(250));
}

#[gtk::test]
fn day_changes_replace_the_previous_theme_state() {
    let (_dir, mut state) = crate::ui::test_state::state();
    state.config.panel.clock = true;
    state.config.panel.title = "%H:%M".into();
    let day = Local::now().date_naive();
    for (hour, class) in [
        (5, NIGHT),
        (6, MORNING),
        (12, AFTERNOON),
        (18, EVENING),
        (22, NIGHT),
    ] {
        let time = day
            .and_hms_opt(hour, 0, 0)
            .expect("valid time of day")
            .and_utc()
            .fixed_offset();
        assert!(state
            .panel
            .render_heading(&state.config.panel, time)
            .is_some());
        assert_eq!(state.panel.header.title.text(), format!("{hour:02}:00"));
        assert!(state.panel.root.has_css_class(class));
        assert_eq!(
            PERIODS
                .iter()
                .filter(|c| state.panel.root.has_css_class(c))
                .count(),
            1
        );
    }
    state.config.panel.clock = false;
    assert!(state.panel.refresh_heading(&state.config.panel).is_none());
    assert!(!state.panel.root.has_css_class(NIGHT));
}
