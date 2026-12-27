use super::*;

#[test]
fn clock_deadlines_align_with_the_next_display_boundary() {
    assert_eq!(tick_delay(false, 58_750), Duration::from_millis(1250));
    assert_eq!(tick_delay(false, 60_000), Duration::from_mins(1));
    assert_eq!(tick_delay(true, 58_750), Duration::from_millis(250));
}

#[gtk::test]
fn day_changes_replace_the_previous_theme_state() {
    let (_dir, mut state) = crate::ui::test_state::state();
    state.config.panel.clock = true;
    state.config.panel.title = "%H:%M".into();
    let day = jiff::civil::date(2026, 1, 1);
    for (hour, class) in [
        (5, NIGHT),
        (6, MORNING),
        (12, AFTERNOON),
        (18, EVENING),
        (22, NIGHT),
    ] {
        let time = day
            .at(hour, 0, 0, 0)
            .to_zoned_datetime(jiff::tz::TimeZone::UTC)
            .expect("UTC hour");
        assert!(state
            .panel
            .render_heading(&state.config.panel, &time)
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
