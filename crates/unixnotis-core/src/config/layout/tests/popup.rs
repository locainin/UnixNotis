use super::super::{PopupConfig, PopupImagePlacement, PopupTransition};

#[test]
fn popup_defaults_limit_the_visible_stack_to_three_notifications() {
    let popup = PopupConfig::default();

    assert_eq!(popup.max_visible, 3);
}

#[test]
fn popup_defaults_keep_the_current_card_composition() {
    let popup = PopupConfig::default();

    assert_eq!(popup.title_lines, 2);
    assert_eq!(popup.body_lines, None);
    assert_eq!(popup.image_placement, PopupImagePlacement::BelowBody);
    assert_eq!(popup.max_primary_actions, 2);
    assert_eq!(popup.transition, PopupTransition::Fade);
    assert_eq!(popup.transition_duration_ms, 200);
}

#[test]
fn popup_defaults_include_edge_clearance_for_card_shadow() {
    let popup = PopupConfig::default();

    // Both left and right margins accommodate the card box-shadow (~17px blur)
    // so the shadow is not clipped at the work-area boundary regardless of anchor.
    assert_eq!(popup.margin.left, 18);
    assert_eq!(popup.margin.right, 18);
    assert_eq!(popup.margin.top, 14);
    assert_eq!(popup.margin.bottom, 14);
}

#[test]
fn omitted_hover_setting_preserves_pause() {
    let popup: PopupConfig = toml::from_str("width = 420").expect("parse partial popup config");

    assert!(popup.pause_on_hover);
    assert_eq!(popup.width, 420);
}

#[test]
fn popup_composition_options_parse_as_small_bounded_choices() {
    let popup: PopupConfig = toml::from_str(
        "title_lines = 1\nbody_lines = 3\nimage_placement = 'above_body'\n\
         max_primary_actions = 1\ntransition = 'slide_down'\ntransition_duration_ms = 320",
    )
    .expect("popup composition settings should parse");

    assert_eq!(popup.title_lines, 1);
    assert_eq!(popup.body_lines, Some(3));
    assert_eq!(popup.image_placement, PopupImagePlacement::AboveBody);
    assert_eq!(popup.max_primary_actions, 1);
    assert_eq!(popup.transition, PopupTransition::SlideDown);
    assert_eq!(popup.transition_duration_ms, 320);
}

#[test]
fn popup_avatar_size_is_bounded_and_zero_disables_it() {
    for (requested, expected) in [(0, 0), (1, 16), (40, 40), (255, 96)] {
        let config = crate::Config::parse(&format!("[popups]\navatar_size = {requested}"))
            .expect("parse avatar size");
        assert_eq!(config.popups.avatar_size, expected);
    }
}

#[test]
fn popup_layout_requires_unique_parts_and_a_summary() {
    let layout = |rows: &str| crate::Config::parse(&format!("[popups.layout]\nrows = {rows}"));
    layout("[['summary','progress'],['body'],['image']]").expect("custom message");
    for rows in [
        "[[]]",
        "[['body']]",
        "[['summary'],['summary']]",
        "[['summary','typo']]",
    ] {
        assert!(layout(rows).is_err(), "{rows}");
    }
}

#[test]
fn single_parts_and_horizontal_rows_can_mix() {
    use crate::PopupPart::{Body, Image, Progress, Summary};
    let config = crate::Config::parse(
        r#"
[popups.layout]
rows = ["summary", ["body", "progress"], "image"]
"#,
    )
    .expect("single parts");
    assert_eq!(
        config.popups.layout.expect("rows").rows,
        [vec![Summary], vec![Body, Progress], vec![Image]]
    );
    assert!(crate::Config::parse("[popups.layout]\nrows = ['summary', ['summary']]").is_err());
}

#[test]
fn card_gaps_and_thumbnail_sizes_are_bounded() {
    let config = crate::Config::parse(
        "[popups]\nthumbnail_size=255\nimage_spacing=255\ntext_spacing=0\n[panel.notification_layout]\ntext_spacing=255\nimage_spacing=0",
    ).expect("valid card settings");
    assert_eq!(config.popups.thumbnail_size, 192);
    assert_eq!(config.popups.image_spacing, 32);
    assert_eq!(config.popups.text_spacing, 0);
    assert_eq!(config.panel.notification_layout.text_spacing, 32);
    assert_eq!(config.panel.notification_layout.image_spacing, 0);
}
