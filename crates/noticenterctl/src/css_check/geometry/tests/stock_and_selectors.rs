use super::super::model::GeometryModel;
use super::super::test_support::collect_geometry_from_contents;
use unixnotis_core::{
    Config, DEFAULT_BASE_CSS, DEFAULT_MEDIA_CSS, DEFAULT_PANEL_CSS, DEFAULT_POPUP_CSS,
    DEFAULT_WIDGETS_CSS,
};

#[test]
fn stock_theme_geometry_is_quiet() {
    let config = Config::default();
    let mut model = GeometryModel::default();
    // Stock CSS is the false-positive guard for the whole geometry checker
    // If this test breaks, the warning surface likely got broader than intended
    for css in [
        DEFAULT_BASE_CSS,
        DEFAULT_PANEL_CSS,
        DEFAULT_POPUP_CSS,
        DEFAULT_WIDGETS_CSS,
        DEFAULT_MEDIA_CSS,
    ] {
        let file_warnings = collect_geometry_from_contents(css, &mut model);
        assert!(file_warnings.is_empty(), "{file_warnings:?}");
    }

    let warnings = model.finalize_warnings(&config);
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn warns_for_unknown_unixnotis_size_selector() {
    let css = r"
        .unixnotis-media-image { min-width: 80px; }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("unknown UnixNotis class"));
}

#[test]
fn models_compound_unixnotis_size_selector() {
    let css = r"
        .unixnotis-media-button.primary { min-width: 44px; }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn keeps_unmodeled_compound_hook_visible() {
    let css = r"
        .unixnotis-panel-action.unixnotis-panel-action-primary {
            min-width: 96px;
        }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("does not model its width"));
}

#[test]
fn keeps_unmodeled_stateful_hook_visible() {
    let css = r"
        .unixnotis-panel-action:hover {
            min-width: 96px;
            padding: 8px 12px;
        }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("does not model its width"));
}

#[test]
fn keeps_unmodeled_descendant_target_visible() {
    let css = r"
        .unixnotis-panel .unixnotis-group-row {
            min-width: 480px;
        }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("does not model its width"));
}

#[test]
fn suppresses_descendant_selector_targeting_plain_gtk_subnode() {
    let css = r"
        .unixnotis-quick-slider trough {
            min-width: 280px;
        }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn suppresses_zero_boundary_margin_resets_but_not_positive_margins() {
    let mut model = GeometryModel::default();
    let safe = collect_geometry_from_contents(
        ".unixnotis-popup-action:first-child { margin-left: 0; }",
        &mut model,
    );
    assert!(safe.is_empty(), "{safe:?}");

    let mut model = GeometryModel::default();
    let unsafe_margin = collect_geometry_from_contents(
        ".unixnotis-popup-action:first-child { margin-left: 12px; }",
        &mut model,
    );
    assert_eq!(unsafe_margin.len(), 1);
    assert!(unsafe_margin[0].contains("does not model its width"));
}

#[test]
fn suppresses_absent_thumbnail_collapse_selector() {
    let css = r"
        .unixnotis-panel-card-no-thumbnail .unixnotis-panel-card-thumbnail {
            margin: 0;
        }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn warns_for_panel_action_width_override_on_unmodeled_hook() {
    let css = r"
        .unixnotis-panel-action {
            min-width: 120px;
            padding: 8px 12px;
            border: 1px solid red;
        }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("does not model its width yet"));
}

#[test]
fn warns_for_panel_search_width_override_on_known_class() {
    // Known live classes should still warn when they are real width owners but not modeled yet
    let css = r"
        .unixnotis-panel-search {
            min-width: 240px;
            padding: 0 24px;
            border: 1px solid red;
        }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("does not model its width yet"));
}

#[test]
fn warns_for_panel_count_width_override_on_known_class() {
    let css = r"
        .unixnotis-panel-count {
            min-width: 120px;
            padding: 2px 20px;
            border: 1px solid red;
        }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("does not model its width yet"));
}

#[test]
fn suppresses_small_panel_count_badge_width_override() {
    let css = r"
        .unixnotis-panel-count {
            min-width: 26px;
            padding: 2px 10px;
            border: 1px solid red;
        }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert!(warnings.is_empty());
}

#[test]
fn warns_for_quick_slider_width_override_on_known_class() {
    let config = Config::parse(
        r#"[widgets]
        rows = [["brightness", "stat.cpu"]]"#,
    )
    .expect("slider layout");
    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(
        ".unixnotis-quick-slider { min-width: 280px; padding: 12px 32px; }",
        &mut model,
    );
    assert!(warnings.is_empty());
    assert!(model
        .finalize_warnings(&config)
        .iter()
        .any(|w| w.contains("widget row 1")));
}

#[test]
fn warns_for_popup_icon_width_override_on_known_class() {
    let css = r"
        .unixnotis-popup-icon {
            min-width: 64px;
            margin-right: 24px;
        }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("does not model its width yet"));
}

#[test]
fn suppresses_small_popup_icon_width_override() {
    let css = r"
        .unixnotis-popup-icon {
            min-width: 24px;
            margin-right: 12px;
        }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert!(warnings.is_empty());
}

#[test]
fn warns_for_group_row_width_override_on_known_hook() {
    let css = r"
        .unixnotis-group-row {
            min-width: 280px;
            padding: 8px 20px;
            border: 1px solid red;
        }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("does not model its width yet"));
}

#[test]
fn warns_for_popup_action_width_override_on_unmodeled_hook() {
    let css = r"
        .unixnotis-popup-action {
            min-width: 140px;
            padding: 6px 12px;
            border: 1px solid red;
        }
    ";

    let mut model = GeometryModel::default();
    let warnings = collect_geometry_from_contents(css, &mut model);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("does not model its width yet"));
}
