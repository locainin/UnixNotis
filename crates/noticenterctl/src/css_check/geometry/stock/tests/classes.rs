use super::super::classes::{is_known_unixnotis_class, known_unixnotis_classes};

#[test]
fn player_button_hooks_are_treated_as_known_public_classes() {
    let classes = known_unixnotis_classes();

    assert!(classes.contains(".unixnotis-media-button-prev"));
    assert!(classes.contains(".unixnotis-media-button-play"));
    assert!(classes.contains(".unixnotis-media-button-next"));
}

#[test]
fn section_header_hooks_are_treated_as_known_public_classes() {
    let classes = known_unixnotis_classes();

    assert!(classes.contains(".unixnotis-section-header"));
    assert!(classes.contains(".unixnotis-recent-section"));
    assert!(classes.contains(".unixnotis-recent-header"));
    assert!(classes.contains(".unixnotis-recent-header-row"));
    assert!(classes.contains(".unixnotis-panel-footer"));
}

#[test]
fn notification_metadata_hooks_are_treated_as_known_public_classes() {
    let classes = known_unixnotis_classes();

    assert!(classes.contains(".unixnotis-panel-card-meta-top"));
    assert!(classes.contains(".unixnotis-panel-card-time-badge"));
    assert!(classes.contains(".unixnotis-panel-card-thumbnail"));
}

#[test]
fn decorative_theme_hooks_are_treated_as_known_public_classes() {
    let classes = known_unixnotis_classes();

    assert!(classes.contains(".unixnotis-panel-edge-top"));
    assert!(classes.contains(".unixnotis-panel-rail-left"));
    assert!(classes.contains(".unixnotis-cut-corner"));
    assert!(classes.contains(".unixnotis-panel-search-shell"));
    assert!(classes.contains(".unixnotis-panel-search-magnifier"));
    assert!(classes.contains(".unixnotis-panel-search-clear"));
    assert!(classes.contains(".unixnotis-panel-search-owned-icons"));
    assert!(classes.contains(".unixnotis-quick-slider-segments"));
    assert!(classes.contains(".unixnotis-info-media"));
    assert!(classes.contains(".unixnotis-info-card-banner"));
    assert!(classes.contains(".unixnotis-panel-action-label-hidden"));
}

#[test]
fn dynamic_widget_kind_hooks_are_treated_as_known_public_classes() {
    assert!(is_known_unixnotis_class(".unixnotis-toggle-kind-wifi"));
    assert!(is_known_unixnotis_class(".unixnotis-stat-kind-ram"));
    assert!(is_known_unixnotis_class(
        ".unixnotis-info-card-kind-weather"
    ));
    assert!(!is_known_unixnotis_class(".unixnotis-stat-kind-"));
}

#[test]
fn mixed_widget_and_panel_state_selectors_are_known() {
    for class in [
        ".unixnotis-layout-mixer",
        ".unixnotis-layout-row",
        ".unixnotis-layout-group",
        ".unixnotis-stat-meter",
        ".unixnotis-panel-empty",
        ".unixnotis-has-critical",
        ".unixnotis-media-playing",
        ".unixnotis-media-paused",
        ".unixnotis-focused",
        ".unixnotis-on-battery",
        ".unixnotis-charging",
        ".unixnotis-dnd",
        ".unixnotis-morning",
        ".unixnotis-evening",
        ".unixnotis-afternoon",
        ".unixnotis-night",
    ] {
        assert!(is_known_unixnotis_class(class), "{class}");
    }
    assert!(!is_known_unixnotis_class(".unixnotis-layout-"));
}

#[test]
fn custom_popup_and_widget_hooks_follow_config_identifiers() {
    for class in [".unixnotis-popup-progress", ".unixnotis-popup-custom-row"] {
        assert!(is_known_unixnotis_class(class), "{class}");
    }
    for prefix in [".unixnotis-rule-", ".unixnotis-widget-id-"] {
        assert!(is_known_unixnotis_class(&format!("{prefix}Job_1-failed")));
        assert!(!is_known_unixnotis_class(prefix));
        assert!(!is_known_unixnotis_class(&format!(
            "{prefix}{}",
            "a".repeat(65)
        )));
    }
}
