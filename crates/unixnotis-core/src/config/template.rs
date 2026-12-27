//! Editable configuration templates shared by the CLI and installer

use anyhow::{Context, Result};
use toml_edit::DocumentMut;

use super::Config;

const HEADER: &str = "# Check edits with `noticenterctl config check`
# Omitted settings use built-in defaults. Each [section] can appear only once
";

/// Render a short starting point with the same values as an empty configuration
///
/// # Errors
///
/// Returns an error if the popup anchor cannot be serialized
pub fn render_starter_config_toml() -> Result<String> {
    let config = Config::default();
    Ok(format!(
        r#"{HEADER}# Print stock settings with `noticenterctl config example --full`

[panel]
# Width in logical pixels, height as a percentage of the usable screen
width = {}
height = {}
search_visible = {}
reduced_motion = {}

[popups]
# Try "top-left", "bottom-left" or "bottom-right"
anchor = {}
max_visible = {}
# Default lifetime in milliseconds for notifications without a requested timeout
default_timeout_ms = {}
pause_on_hover = {}

[sound]
enabled = {}

[history]
# Zero keeps only live notifications. Set this to 50 to keep the last 50 closed items
max_entries = {}

# Uncomment the rule below to silence popups and sounds from a specific app
# [[rules]]
# claimed_app = "Example"
# no_popup = true
# silent = true
"#,
        config.panel.width,
        config.panel.height,
        config.panel.search_visible,
        config.panel.reduced_motion,
        toml::Value::try_from(config.popups.anchor)?,
        config.popups.max_visible,
        config.popups.default_timeout_ms,
        config.popups.pause_on_hover,
        config.sound.enabled,
        config.history.max_entries,
    ))
}

/// Render the full stock configuration with editing guidance
///
/// # Errors
///
/// Returns an error if serialization fails or the panel settings are missing
pub fn render_default_config_toml(config: &Config) -> Result<String> {
    let serialized = toml::to_string_pretty(config).context("serialize default config")?;
    let mut document = serialized.parse::<DocumentMut>()?;
    // An empty inline array would prevent appending a [[rules]] table
    if config.rules.is_empty() {
        document.remove("rules");
    }
    let panel = document
        .get_mut("panel")
        .and_then(toml_edit::Item::as_table_mut)
        .context("missing panel settings")?;

    // Attach comments to keys so a matching substring inside a user value is never edited
    for (field, comment) in [
        ("height", "# Vertical size as a percent of usable monitor height after margins\n# Exact pixel height override for advanced users\n# height_override = 1487\n"),
        ("reduced_motion", "# Disable panel animation and moving text\n"),
    ] {
        panel.key_mut(field).with_context(|| format!("missing panel.{field}"))?
            .leaf_decor_mut().set_prefix(comment);
    }
    Ok(format!("{HEADER}\n{document}"))
}

#[cfg(test)]
#[path = "tests/template.rs"]
mod tests;
