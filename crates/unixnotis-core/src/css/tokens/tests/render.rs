use super::super::build_theme_css;
use crate::ThemeConfig;

#[test]
fn theme_custom_properties_stay_additive() {
    let overrides = build_theme_css(&ThemeConfig {
        border_width: 2,
        card_radius: 12,
        surface_alpha: 0.88,
        ..ThemeConfig::default()
    });

    for expected in [
        ":root {",
        "--unixnotis-border-width: 2px;",
        "--unixnotis-card-radius: 12px;",
        "--unixnotis-notification-card-radius: 12px;",
        "--unixnotis-panel-card-padding-y: 9px;",
        "--unixnotis-popup-card-padding-y: 10px;",
        "--unixnotis-popup-reveal-duration: 200ms;",
        "--unixnotis-media-card-radius: 18px;",
        "--unixnotis-media-title-font-size: 13px;",
        "--unixnotis-ui-font-family: \"Inter\", \"SF Pro Text\",",
        "--unixnotis-monospace-font-family: \"CaskaydiaCove Nerd Font Mono\",",
        "--unixnotis-accent-color: @unixnotis-accent;",
        "--unixnotis-surface-alpha: 0.88;",
        "--unixnotis-card-alpha: 0.94;",
    ] {
        assert!(
            overrides.contains(expected),
            "token output should contain {expected}"
        );
    }
}

#[test]
fn theme_tokens_trim_float_values_without_losing_fraction() {
    let overrides = build_theme_css(&ThemeConfig {
        border_width: 3,
        card_radius: 10,
        surface_alpha: 0.5,
        surface_strong_alpha: 1.0,
        card_alpha: 0.125,
        ..ThemeConfig::default()
    });

    for expected in [
        "--unixnotis-border-width: 3px;",
        "--unixnotis-surface-alpha: 0.5;",
        "--unixnotis-surface-strong-alpha: 1;",
        "--unixnotis-card-alpha: 0.125;",
    ] {
        assert!(
            overrides.contains(expected),
            "trimmed output should contain {expected}"
        );
    }
}

#[test]
fn theme_color_overrides_include_card_alpha() {
    let overrides = build_theme_css(&ThemeConfig {
        card_alpha: 0.42,
        ..ThemeConfig::default()
    });

    assert!(
        overrides.contains("@define-color unixnotis-card alpha(@unixnotis-card-base, 0.42);"),
        "output should preserve the configured card alpha"
    );
}
