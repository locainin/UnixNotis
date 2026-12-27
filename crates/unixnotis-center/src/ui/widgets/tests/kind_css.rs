use super::widget_kind_css_class;

#[test]
fn kind_css_class_sanitizes_to_stable_token() {
    assert_eq!(
        widget_kind_css_class("unixnotis-toggle-kind-", "WiFi"),
        Some("unixnotis-toggle-kind-wifi".to_string())
    );
    assert_eq!(
        widget_kind_css_class("unixnotis-stat-kind-", "RAM %#$ Thing"),
        Some("unixnotis-stat-kind-ram-thing".to_string())
    );
    assert_eq!(
        widget_kind_css_class("unixnotis-stat-kind-", "  !!!  "),
        None
    );
}

#[gtk::test]
fn widget_ids_style_the_individual_roots_alongside_kind_classes() {
    use crate::ui::widgets::{
        cards::CardGrid, stats::StatGrid, toggles::ToggleGrid, CommandSlider,
    };
    use gtk::prelude::*;
    use unixnotis_core::{Config, IconAssetResolver};

    let widgets = Config::parse(
        r#"
        [widgets.volume]
        id = "speakers"
        [[widgets.cards]]
        enabled = true
        id = "forecast-day"
        kind = "weather"
        [[widgets.cards]]
        enabled = true
        id = "forecast-night"
        kind = "weather"
        [[widgets.stats]]
        enabled = true
        id = "cores"
        [[widgets.toggles]]
        enabled = true
        id = "Office_1"
    "#,
    )
    .expect("widget settings")
    .widgets;
    let icons = IconAssetResolver::new(std::path::Path::new("."));
    let cards = CardGrid::new(&widgets, &icons).expect("enabled cards");
    let stats = StatGrid::new(&widgets, &icons).expect("enabled stat");
    let toggles = ToggleGrid::new(&widgets, &icons).expect("enabled toggle");
    let volume = CommandSlider::new(widgets.volume, "test-slider");

    let child = |grid: &gtk::FlowBox, index| {
        grid.child_at_index(index)
            .expect("grid slot")
            .child()
            .expect("widget")
    };
    let day = child(cards.root(), 0);
    let night = child(cards.root(), 1);
    assert!(day.has_css_class("unixnotis-info-card-kind-weather"));
    assert!(day.has_css_class("unixnotis-widget-id-forecast-day"));
    assert!(night.has_css_class("unixnotis-widget-id-forecast-night"));
    assert!(!night.has_css_class("unixnotis-widget-id-forecast-day"));
    assert!(child(stats.root(), 0).has_css_class("unixnotis-widget-id-cores"));
    assert!(child(toggles.root(), 0).has_css_class("unixnotis-widget-id-Office_1"));
    assert!(volume.root.has_css_class("unixnotis-widget-id-speakers"));
}
