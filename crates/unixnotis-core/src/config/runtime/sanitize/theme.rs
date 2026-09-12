use super::{MAX_BORDER_WIDTH, MAX_CARD_RADIUS, MAX_CORNER_CUT, MAX_DECORATION_HEIGHT};
use crate::{Config, ThemeConfig};

pub(super) fn sanitize_theme_config(config: &mut Config) {
    let theme = &mut config.theme;
    // NaN and infinity cannot be clamped reliably, so reset the whole alpha set together
    let needs_theme_defaults = !theme.surface_alpha.is_finite()
        || !theme.surface_strong_alpha.is_finite()
        || !theme.card_alpha.is_finite()
        || !theme.shadow_soft_alpha.is_finite()
        || !theme.shadow_strong_alpha.is_finite();

    if needs_theme_defaults {
        let theme_defaults = ThemeConfig::default();
        clamp_alpha(&mut theme.surface_alpha, theme_defaults.surface_alpha);
        clamp_alpha(
            &mut theme.surface_strong_alpha,
            theme_defaults.surface_strong_alpha,
        );
        clamp_alpha(&mut theme.card_alpha, theme_defaults.card_alpha);
        clamp_alpha(
            &mut theme.shadow_soft_alpha,
            theme_defaults.shadow_soft_alpha,
        );
        clamp_alpha(
            &mut theme.shadow_strong_alpha,
            theme_defaults.shadow_strong_alpha,
        );
    } else {
        // Finite values keep user intent and only trim the unsafe range
        clamp_alpha_finite(&mut theme.surface_alpha);
        clamp_alpha_finite(&mut theme.surface_strong_alpha);
        clamp_alpha_finite(&mut theme.card_alpha);
        clamp_alpha_finite(&mut theme.shadow_soft_alpha);
        clamp_alpha_finite(&mut theme.shadow_strong_alpha);
    }

    // CSS generation reads these directly, so keep values inside simple visual bounds
    config.theme.border_width = config.theme.border_width.min(MAX_BORDER_WIDTH);
    config.theme.card_radius = config.theme.card_radius.min(MAX_CARD_RADIUS);
    config.theme.notification_corners.top_left = config
        .theme
        .notification_corners
        .top_left
        .min(MAX_CORNER_CUT);
    config.theme.notification_corners.top_right = config
        .theme
        .notification_corners
        .top_right
        .min(MAX_CORNER_CUT);
    config.theme.notification_corners.bottom_right = config
        .theme
        .notification_corners
        .bottom_right
        .min(MAX_CORNER_CUT);
    config.theme.notification_corners.bottom_left = config
        .theme
        .notification_corners
        .bottom_left
        .min(MAX_CORNER_CUT);
    config.theme.notification_decoration.top_height = config
        .theme
        .notification_decoration
        .top_height
        .min(MAX_DECORATION_HEIGHT);
    config.theme.notification_decoration.bottom_height = config
        .theme
        .notification_decoration
        .bottom_height
        .min(MAX_DECORATION_HEIGHT);
}

const fn clamp_alpha(value: &mut f32, fallback: f32) {
    if !value.is_finite() {
        *value = fallback;
        return;
    }
    *value = value.clamp(0.0, 1.0);
}

const fn clamp_alpha_finite(value: &mut f32) {
    *value = value.clamp(0.0, 1.0);
}

#[cfg(test)]
#[path = "tests/theme.rs"]
mod tests;
