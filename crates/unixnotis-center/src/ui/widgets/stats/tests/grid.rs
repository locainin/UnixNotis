use gtk::prelude::*;
use std::time::{Duration, Instant};
use unixnotis_core::css::hooks::panel_shell;
use unixnotis_core::{IconAssetResolver, WidgetsConfig};

use super::StatGrid;

#[gtk::test]
fn stat_deadline_excludes_hidden_grids() {
    let resolver = IconAssetResolver::new(std::path::Path::new("."));
    let config = WidgetsConfig::default();
    let grid = StatGrid::new(&config, &resolver).expect("stat grid");
    let now = Instant::now();
    assert_eq!(grid.next_refresh_in(now), Some(Duration::ZERO));
    grid.root().set_visible(false);
    assert_eq!(grid.next_refresh_in(now), None);
}

#[gtk::test]
fn removing_stats_clears_panel_power_state() {
    let (_dir, mut state) = crate::ui::test_state::state();
    let previous = state.config.widgets.clone();
    state.config.widgets.stats = WidgetsConfig::default().stats;
    state.sync_widget_sections(Some(&previous));
    state.panel.root.add_css_class(panel_shell::CHARGING);

    let previous = state.config.widgets.clone();
    state.config.widgets.stats.clear();
    state.sync_widget_sections(Some(&previous));
    assert!(!state.panel.root.has_css_class(panel_shell::CHARGING));
}

#[gtk::test]
fn stat_meter_tracks_percentages_and_capacity_without_stale_values() {
    let config = unixnotis_core::Config::parse("[[widgets.stats]]\nenabled=true\nmeter=true")
        .expect("stat with meter");
    let item = super::StatItem::new(
        config.widgets.stats[0].clone(),
        &IconAssetResolver::new(std::path::Path::new(".")),
    );
    let meter = item
        .root()
        .last_child()
        .expect("meter child")
        .downcast::<gtk::ProgressBar>()
        .expect("configured meter");
    assert!(!meter.get_visible());
    for (text, fraction) in [
        ("42.5%", 0.425),
        ("2.5/10.0 GB", 0.25),
        ("100%", 1.0),
        ("0%", 0.0),
    ] {
        item.apply_value(text);
        assert!(meter.get_visible());
        assert!((meter.fraction() - fraction).abs() < f64::EPSILON);
    }
    for text in ["n/a", "3/0", "NaN%", "-2%", "112%", "1999/12/31"] {
        item.apply_value(text);
        assert!(!meter.get_visible(), "{text}");
    }
}
