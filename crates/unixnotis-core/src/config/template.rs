//! Editable configuration templates shared by the CLI and installer

use anyhow::{Context, Result};
use toml_edit::DocumentMut;

use super::Config;

const GROUPING: &str =
    "# Group by app with \"collapsed\" or \"expanded\", or show individual cards with \"flat\"\n";
const DENSITY: &str =
    "# Choose compact or comfortable, or override individual gaps in logical pixels (0 to 64)
# section_spacing = 6
# slider_spacing = 6
";
const TRANSITIONS: &str = "# Choose fade, slide_up, slide_down, slide_left, slide_right or none\n";

const TEXT_GAP: &str = "# Vertical gap between message rows, 0 to 32 logical pixels\n";
const IMAGE_GAP: &str = "# Gap between the lead image and the message, 0 to 32 logical pixels\n";
const POPUP_EXAMPLE: &str = r#"# Optional message layout and rule. Omitted parts take no space
# [popups.layout]
# rows = [["summary", "progress"], "body", "image"]
# [[rules]]
# category = "transfer"
# style = "download"
# popup_timeout_ms = 2200
"#;

const HEADER: &str = "# Check edits with `noticenterctl config check`
# Omitted settings use built-in defaults. Each [section] can appear only once
";

/// Render a short starting point with the same values as an empty configuration
///
/// # Errors
///
/// Returns an error if a layout choice cannot be serialized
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
# Set to true to start with quick settings collapsed
widgets_collapsed = {}

[panel.notification_layout]
{GROUPING}grouping = {}
row_spacing = {}
# Optional gaps inside a card, from 0 to 32 logical pixels
# text_spacing = 2
# image_spacing = 8

[widgets]
{DENSITY}density = {}
grid_spacing = {}

[popups]
# Try "top-left", "bottom-left" or "bottom-right"
anchor = {}
max_visible = {}
# Default lifetime in milliseconds for notifications without a requested timeout
default_timeout_ms = {}
pause_on_hover = {}
# The same gaps work here. Set image_placement = "hidden" to hide thumbnails
# text_spacing = 2
# image_spacing = 8
# thumbnail_size = 64
{TRANSITIONS}transition = {}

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

{POPUP_EXAMPLE}"#,
        config.panel.width,
        config.panel.height,
        config.panel.search_visible,
        config.panel.reduced_motion,
        config.panel.widgets_collapsed,
        toml::Value::try_from(config.panel.notification_layout.grouping)?,
        config.panel.notification_layout.row_spacing,
        toml::Value::try_from(config.widgets.density)?,
        config.widgets.grid_spacing,
        toml::Value::try_from(config.popups.anchor)?,
        config.popups.max_visible,
        config.popups.default_timeout_ms,
        config.popups.pause_on_hover,
        toml::Value::try_from(config.popups.transition)?,
        config.sound.enabled,
        config.history.max_entries,
    ))
}

/// Render the full stock configuration with editing guidance
///
/// # Errors
///
/// Returns an error if serialization fails or a documented setting is missing
pub fn render_default_config_toml(config: &Config) -> Result<String> {
    let serialized = toml::to_string_pretty(config).context("serialize default config")?;
    let mut document = serialized.parse::<DocumentMut>()?;
    // An empty inline array would prevent appending a [[rules]] table
    if config.rules.is_empty() {
        document.remove("rules");
    }
    // Attach comments to keys so a matching substring inside a user value is never edited
    for (section, field, comment) in [
        (
            "panel",
            "height",
            "# Vertical size as a percent of usable monitor height after margins\n# Exact pixel height override for advanced users\n# height_override = 1487\n",
        ),
        ("widgets", "density", DENSITY),
        ("widgets", "refresh_interval_ms", "# Slider polling in milliseconds, 0 disables periodic reads\n"),
        ("widgets", "refresh_interval_slow_ms", "# Toggle, stat and card polling in milliseconds, 0 keeps only initial reads and events\n"),
        ("widgets", "grid_spacing", "# Space between toggle, stat and card rows and columns, from 0 to 64 logical pixels\n"),
        ("panel", "widgets_collapsed", "# Set to true to start with quick settings collapsed\n"),
        ("panel", "clock", "# Format title and subtitle as local time, e.g. title = \"%H:%M\" and subtitle = \"%A, %B %-d\"\n"),
        ("panel", "actions_in_header", "# Put controls beside the heading. Icon-only actions fit best on narrow panels\n"),
        ("panel", "activity_strip", "# Click a bar to filter by arrival time, or click it again to reset\n"),
        ("panel", "fit_content", "# Let the panel shrink to fit the feed, using the height above as a ceiling\n"),
        ("panel", "count_format", "# Use {total} in the count and {matching} in the filtered count\n"),
        ("panel", "count_visible", "# Show the notification count beside the title\n"),
        ("panel", "reduced_motion", "# Disable panel animation and moving text, including popup transitions\n"),
        ("panel", "reveal_duration_ms", "# Search and quick settings reveal duration, from 0 to 5000 milliseconds\n"),
        ("panel", "cards_label", "# Heading above the cards, empty hides the heading\n"),
        ("panel.notification_layout", "grouping", GROUPING),
        ("panel.notification_layout", "avatar_size", "# Conversation avatars, 16 to 96 logical pixels\n"),
        ("panel.notification_layout", "thumbnail_size", "# Content and decorative images, 16 to 192 logical pixels when panel.notification_thumbnails_visible is true\n"),
        (
            "panel.notification_layout",
            "stack_layers",
            "# Rear cards behind a collapsed group, from 0 to 2\n",
        ),
        (
            "panel.notification_layout",
            "row_spacing",
            "# Space below headers and cards, from 0 to 32 logical pixels\n",
        ),
        ("panel.notification_layout", "text_spacing", TEXT_GAP),
        ("panel.notification_layout", "image_spacing", IMAGE_GAP),
        ("popups", "text_spacing", TEXT_GAP),
        ("popups", "image_spacing", IMAGE_GAP),
        ("popups", "thumbnail_size", "# Content images, 16 to 192 logical pixels\n"),
        ("popups", "transition", TRANSITIONS),
        (
            "popups",
            "avatar_size",
            "# Conversation avatars use 16 to 96 logical pixels, or 0 to hide\n",
        ),
    ] {
        let table = section
            .split('.')
            .try_fold(document.as_table_mut(), |table, name| {
                table.get_mut(name)?.as_table_mut()
            })
            .with_context(|| format!("missing {section} settings"))?;
        table
            .key_mut(field)
            .with_context(|| format!("missing {section}.{field}"))?
            .leaf_decor_mut()
            .set_prefix(comment);
    }
    let example = if config.popups.layout.is_none() {
        POPUP_EXAMPLE
    } else {
        ""
    };
    Ok(format!("{HEADER}\n{document}\n{example}"))
}

#[cfg(test)]
#[path = "tests/template.rs"]
mod tests;
