//! Current configuration schema deserialization

use serde::de::IntoDeserializer;

use super::super::{Config, SliderWidgetConfig, CURRENT_CONFIG_VERSION};

pub(in crate::config) fn deserialize_current_config(
    contents: &str,
) -> Result<(Config, Vec<String>), String> {
    let mut document = contents
        .parse::<toml::Value>()
        .map_err(|error| error.to_string())?;
    validate_current_version(&document)?;
    let missing_brightness_options = fill_brightness_defaults(&mut document)?;

    let mut ignored_keys = Vec::new();
    let deserializer = document.into_deserializer();
    // Unknown fields remain visible to diagnostics without weakening serde validation
    let mut config = serde_ignored::deserialize(deserializer, |path| {
        // This runtime-only field is intentionally ignored for stock theme compatibility
        let path = path.to_string();
        if path != "theme.mode" {
            ignored_keys.push(path);
        }
    })
    .map_err(|error| error.to_string())?;
    restore_brightness_optional_defaults(&mut config, missing_brightness_options);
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
    let Some(root) = document.as_table_mut() else {
        return Ok(None);
    };
    let Some(widgets) = root.get_mut("widgets").and_then(toml::Value::as_table_mut) else {
        return Ok(None);
    };
    let Some(brightness) = widgets
        .get_mut("brightness")
        .and_then(toml::Value::as_table_mut)
    else {
        return Ok(None);
    };

    let missing_options = MissingBrightnessOptions {
        icon_muted: !brightness.contains_key("icon_muted"),
        toggle_cmd: !brightness.contains_key("toggle_cmd"),
        watch_cmd: !brightness.contains_key("watch_cmd"),
    };
    let defaults = SliderWidgetConfig::default_brightness();
    let default_value = toml::Value::try_from(&defaults)
        .map_err(|error| format!("failed to serialize brightness defaults: {error}"))?;
    let Some(defaults) = default_value.as_table() else {
        return Err("brightness defaults must serialize as a TOML table".to_string());
    };

    // Existing keys win, while omitted scalar and command fields receive the brightness profile
    for (key, value) in defaults {
        brightness
            .entry(key.clone())
            .or_insert_with(|| value.clone());
    }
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

fn validate_current_version(document: &toml::Value) -> Result<(), String> {
    let root = document
        .as_table()
        .ok_or_else(|| "configuration root must be a TOML table".to_string())?;
    let version = match root.get("config_version") {
        None => 0,
        Some(toml::Value::Integer(version)) if *version >= 0 => u32::try_from(*version)
            .map_err(|_error| format!("unsupported config version {version}"))?,
        Some(_) => return Err("config_version must be a non-negative integer".to_string()),
    };
    if version != CURRENT_CONFIG_VERSION {
        // A clean schema break prevents old fields from receiving silently changed semantics
        return Err(format!("unsupported config version {version}"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/schema.rs"]
mod tests;
