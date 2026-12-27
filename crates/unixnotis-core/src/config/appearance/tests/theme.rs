use super::{CutCorners, NotificationDecorationConfig, ThemeConfig};

#[test]
fn default_theme_opacity_values_stay_within_css_alpha_bounds() {
    let theme = ThemeConfig::default();

    for alpha in [
        theme.surface_alpha,
        theme.surface_strong_alpha,
        theme.card_alpha,
        theme.shadow_soft_alpha,
        theme.shadow_strong_alpha,
    ] {
        assert!((0.0..=1.0).contains(&alpha));
    }
}

#[test]
fn default_theme_keeps_notification_corner_clipping_disabled() {
    let theme = ThemeConfig::default();

    assert!(!theme.notification_corners.is_active());
}

#[test]
fn default_theme_keeps_notification_decorations_disabled() {
    let theme = ThemeConfig::default();

    assert_eq!(
        theme.notification_decoration,
        NotificationDecorationConfig::default()
    );
}

#[test]
fn notification_decoration_config_round_trips_as_a_small_theme_value() {
    let config = NotificationDecorationConfig {
        top_height: 24,
        bottom_height: 18,
    };
    let encoded = toml::to_string(&config).expect("serialize decoration config");
    let decoded: NotificationDecorationConfig =
        toml::from_str(&encoded).expect("deserialize decoration config");

    assert_eq!(decoded, config);
}

#[test]
fn every_individual_cut_corner_enables_clipping() {
    for corners in [
        CutCorners {
            top_left: 1,
            ..CutCorners::default()
        },
        CutCorners {
            top_right: 1,
            ..CutCorners::default()
        },
        CutCorners {
            bottom_right: 1,
            ..CutCorners::default()
        },
        CutCorners {
            bottom_left: 1,
            ..CutCorners::default()
        },
    ] {
        assert!(corners.is_active());
    }
}
