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
fn popup_config_without_hover_setting_enables_pause_for_upgrade_compatibility() {
    let popup: PopupConfig = toml::from_str("width = 420")
        .expect("popup config written before hover pause should parse");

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
