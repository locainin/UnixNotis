//! Configuration deserialization and defaults for shared table types

use serde::de::IntoDeserializer;

use super::{Config, SliderWidgetConfig};

pub(super) fn deserialize_config(contents: &str) -> Result<(Config, Vec<String>), String> {
    let mut document = contents
        .parse::<toml::Value>()
        .map_err(|error| error.to_string())?;
    // Serde has one default per type, but several sections share a type with different defaults
    if let Some(panel) = document.get_mut("panel") {
        let defaults = crate::PanelConfig::default();
        fill_table(panel, "margin", defaults.margin)?;
        for (key, action) in [
            ("focus_action", defaults.focus_action),
            ("dnd_action", defaults.dnd_action),
            ("clear_action", defaults.clear_action),
            ("search_action", defaults.search_action),
            ("close_action", defaults.close_action),
        ] {
            fill_table(panel, key, action)?;
        }
    }
    if let Some(popups) = document.get_mut("popups") {
        fill_table(popups, "margin", crate::PopupConfig::default().margin)?;
    }
    let missing_brightness_options = fill_brightness_defaults(&mut document)?;

    let mut ignored_keys = Vec::new();
    let deserializer = document.into_deserializer();
    // Unknown fields remain visible to diagnostics without weakening serde validation
    let mut config = serde_ignored::deserialize(deserializer, |path| {
        ignored_keys.push(path.to_string());
    })
    .map_err(|error| error.to_string())?;
    restore_brightness_optional_defaults(&mut config, missing_brightness_options);
    config.widgets.validate_ids()?;
    if let Some(layout) = &config.popups.layout {
        layout.validate()?;
    }
    for (index, rule) in config.rules.iter().enumerate() {
        if rule
            .style
            .as_deref()
            .is_some_and(|id| !crate::valid_style_id(id))
        {
            return Err(format!(
                "rules[{index}].style requires 1–64 ASCII letters, digits, underscores or hyphens"
            ));
        }
    }
    if config.panel.clock {
        // Trial rendering also catches parse-only directives such as %#z
        for (field, pattern) in [
            ("title", &config.panel.title),
            ("subtitle", &config.panel.subtitle),
        ] {
            if chrono::DateTime::UNIX_EPOCH
                .format(pattern)
                .write_to(&mut String::new())
                .is_err()
            {
                return Err(format!(
                    "invalid clock format in panel.{field}, use %% for a literal percent sign"
                ));
            }
        }
    }
    Ok((config, ignored_keys))
}

struct MissingBrightnessOptions {
    // TOML cannot represent an explicit `None`, so these keys need post-deserialize restoration
    icon_muted: bool,
    toggle_cmd: bool,
    watch_cmd: bool,
}

fn fill_brightness_defaults(
    document: &mut toml::Value,
) -> Result<Option<MissingBrightnessOptions>, String> {
    let Some(widgets) = document.get_mut("widgets") else {
        return Ok(None);
    };
    let Some(brightness) = widgets.get("brightness").and_then(toml::Value::as_table) else {
        return Ok(None);
    };
    let missing_options = MissingBrightnessOptions {
        icon_muted: !brightness.contains_key("icon_muted"),
        toggle_cmd: !brightness.contains_key("toggle_cmd"),
        watch_cmd: !brightness.contains_key("watch_cmd"),
    };
    fill_table(
        widgets,
        "brightness",
        SliderWidgetConfig::default_brightness(),
    )?;
    Ok(Some(missing_options))
}

fn restore_brightness_optional_defaults(
    config: &mut Config,
    missing_options: Option<MissingBrightnessOptions>,
) {
    let Some(missing_options) = missing_options else {
        return;
    };
    let defaults = SliderWidgetConfig::default_brightness();
    if missing_options.icon_muted {
        config.widgets.brightness.icon_muted = defaults.icon_muted;
    }
    if missing_options.toggle_cmd {
        config.widgets.brightness.toggle_cmd = defaults.toggle_cmd;
    }
    if missing_options.watch_cmd {
        config.widgets.brightness.watch_cmd = defaults.watch_cmd;
    }
}

fn fill_table(
    section: &mut toml::Value,
    key: &str,
    defaults: impl serde::Serialize,
) -> Result<(), String> {
    let Some(table) = section.get_mut(key).and_then(toml::Value::as_table_mut) else {
        // Leave absent sections and type errors to the normal deserializer
        return Ok(());
    };
    let defaults = toml::Table::try_from(defaults).map_err(|error| error.to_string())?;
    for (field, value) in defaults {
        // Replace command tables as a unit so a custom program never inherits stock arguments
        table.entry(field).or_insert(value);
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/schema.rs"]
mod tests;
