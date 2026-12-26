//! GTK named colors and custom properties shared by rendering and validation

use crate::config::ThemeConfig;

use super::layout::layout_tokens;
use super::model::{clamp_alpha, theme_card_style_values};
use super::palette::color_alias_tokens;

#[must_use]
pub fn build_theme_css(theme: &ThemeConfig) -> String {
    let surface_alpha = clamp_alpha(theme.surface_alpha);
    let surface_strong_alpha = clamp_alpha(theme.surface_strong_alpha);
    let card_style = theme_card_style_values(theme);
    let card_alpha = card_style.card_alpha;
    let shadow_soft = clamp_alpha(theme.shadow_soft_alpha);
    let shadow_strong = clamp_alpha(theme.shadow_strong_alpha);

    // GTK named colors supply the palette referenced by the custom properties below
    let mut block = format!(
        r"
@define-color unixnotis-surface alpha(@unixnotis-surface-base, {surface_alpha});
@define-color unixnotis-surface-strong alpha(@unixnotis-surface-strong-base, {surface_strong_alpha});
@define-color unixnotis-card alpha(@unixnotis-card-base, {card_alpha});
@define-color unixnotis-shadow-soft alpha(#000000, {shadow_soft});
@define-color unixnotis-shadow-strong alpha(#000000, {shadow_strong});
"
    );
    block.push_str(":root {\n");
    push_px_token(
        &mut block,
        "--unixnotis-border-width",
        card_style.border_width_px,
    );
    push_px_token(
        &mut block,
        "--unixnotis-card-radius",
        card_style.card_radius_px,
    );
    // Stack shells use the same dynamic radius as foreground notification cards
    push_px_token(
        &mut block,
        "--unixnotis-notification-card-radius",
        card_style.card_radius_px,
    );
    push_alpha_token(&mut block, "--unixnotis-surface-alpha", surface_alpha);
    push_alpha_token(
        &mut block,
        "--unixnotis-surface-strong-alpha",
        surface_strong_alpha,
    );
    push_alpha_token(&mut block, "--unixnotis-card-alpha", card_alpha);
    push_alpha_token(&mut block, "--unixnotis-shadow-soft-alpha", shadow_soft);
    push_alpha_token(&mut block, "--unixnotis-shadow-strong-alpha", shadow_strong);

    for (name, value) in color_alias_tokens() {
        push_raw_token(&mut block, name, value);
    }
    for (name, value) in layout_tokens() {
        push_raw_token(&mut block, name, value);
    }

    block.push_str("}\n");
    block
}

fn push_px_token(block: &mut String, name: &str, value: f32) {
    block.push_str(&format!("  {name}: {}px;\n", trim_float(value)));
}

fn push_alpha_token(block: &mut String, name: &str, value: f32) {
    block.push_str(&format!("  {name}: {};\n", trim_float(value)));
}

fn push_raw_token(block: &mut String, name: &str, value: &str) {
    block.push_str(&format!("  {name}: {value};\n"));
}

fn trim_float(value: f32) -> String {
    // Removing trailing zeroes keeps generated diagnostics readable
    let mut text = format!("{value:.4}");
    while text.contains('.') && text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}
