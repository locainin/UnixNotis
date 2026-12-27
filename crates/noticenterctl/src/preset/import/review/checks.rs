//! Import validation helpers for hostile preset content
//!
//! These checks run before import writes anything to disk so
//! crafted bundles fail early instead of escaping through later setup steps

use anyhow::{anyhow, Context, Result};
use std::collections::HashSet;
use std::path::Path;
use toml::Value;
use unixnotis_core::{
    validate_icon_asset_contents, validate_icon_asset_reference, Config, ThemePaths,
};

use super::super::super::archive::BundleFile;
use super::super::super::command_rules::{
    collect_command_references_from_config, validate_config_command_paths_stay_in_root,
};
use super::super::super::icon_assets::visit_icon_assets;
use super::super::super::pathing::normalize_lexical_path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::preset) struct ImportedExecContent<'a> {
    // Command slots are shown back to the user before import continues
    pub(in crate::preset) commands: Vec<ImportedExecCommand>,
    // Borrow the archive until confirmation so review never copies payload bytes
    pub(in crate::preset) files: Vec<&'a BundleFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::preset) struct ImportedExecCommand {
    // Slot path keeps the warning tied to the exact config field
    pub(in crate::preset) slot: String,
    pub(in crate::preset) command: String,
}

pub(in crate::preset::import) fn review_import_config<'a>(
    config_dir: &Path,
    config_bytes: &[u8],
    mut files: Vec<&'a BundleFile>,
) -> Result<(ImportedExecContent<'a>, ThemePaths)> {
    let config_text =
        std::str::from_utf8(config_bytes).context("preset config.toml is not valid UTF-8")?;
    // Apply runtime limits before inspecting explicit fields from the same bounded input
    let config =
        Config::parse(config_text).context("parse bundled config.toml for import validation")?;
    let paths = validate_import_config_paths(config_dir, &config)?;

    // Only the original document distinguishes explicitly supplied commands from defaults
    let document: Value =
        toml::from_str(config_text).context("parse bundled config.toml for icon asset checks")?;
    validate_imported_icon_assets(&document, &files)?;
    let commands = collect_explicit_exec_commands(&config, &document);
    // Commands and scripts can pass any neighboring file to an interpreter or loader
    if commands.is_empty() && !files.iter().any(|file| import_file_looks_executable(file)) {
        files.clear();
    }
    Ok((ImportedExecContent { commands, files }, paths))
}

fn validate_imported_icon_assets(document: &Value, bundle_files: &[&BundleFile]) -> Result<()> {
    visit_icon_assets(document, |slot, asset| {
        validate_icon_asset_reference(asset).with_context(|| {
            format!("preset import blocked because {slot} has an invalid icon_asset")
        })?;
        let Some(file) = bundle_files
            .iter()
            .find(|file| file.relative_path == Path::new(asset))
        else {
            // Optional missing assets preserve the documented theme-icon fallback behavior
            return Ok(());
        };
        if file.mode & 0o111 != 0 {
            return Err(anyhow!(
                "preset import blocked because {slot} references executable icon asset {asset}"
            ));
        }
        validate_icon_asset_contents(asset, &file.contents).with_context(|| {
            format!("preset import blocked because {slot} references unsafe icon asset {asset}")
        })?;
        Ok(())
    })
}

pub(in crate::preset::import) fn validate_import_config_paths(
    config_dir: &Path,
    config: &Config,
) -> Result<ThemePaths> {
    // Use the same containment rules before review and after reading back the live config
    let theme_paths = config.resolve_theme_paths_from(config_dir);
    validate_resolved_theme_paths_stay_in_root(config_dir, &theme_paths)?;
    validate_config_command_paths_stay_in_root(config_dir, config, "preset import blocked")?;
    Ok(theme_paths)
}

fn validate_resolved_theme_paths_stay_in_root(
    config_dir: &Path,
    theme_paths: &ThemePaths,
) -> Result<()> {
    // Normalize the root first so `../` tricks are compared against the real final location
    let normalized_root = normalize_lexical_path(config_dir);

    for (slot_name, path) in [
        ("base_css", &theme_paths.base_css),
        ("panel_css", &theme_paths.panel_css),
        ("popup_css", &theme_paths.popup_css),
        ("widgets_css", &theme_paths.widgets_css),
        ("media_css", &theme_paths.media_css),
    ] {
        // Normalize each target so lexical parent traversal cannot hide outside writes
        let normalized_path = normalize_lexical_path(path);
        // Absolute or host-specific theme targets would let post-import setup escape the config root
        if !normalized_path.starts_with(&normalized_root) {
            return Err(anyhow!(
                "preset import blocked because theme.{} tries to leave the UnixNotis config directory: {}",
                slot_name,
                path.display()
            ));
        }
    }

    Ok(())
}

fn import_file_looks_executable(file: &BundleFile) -> bool {
    // Explicit execute bits are the clearest signal that a preset carries runnable payload
    if file.mode & 0o111 != 0 {
        return true;
    }

    // Script roots are treated as executable content even when the bundle did not preserve mode
    // A shell-based widget command can run these files directly through `sh path`
    file.relative_path.starts_with("scripts")
}

fn collect_explicit_exec_commands(config: &Config, document: &Value) -> Vec<ImportedExecCommand> {
    let explicit_slots = collect_known_explicit_exec_slots(document);

    collect_command_references_from_config(config)
        .into_iter()
        // Defaults are useful at runtime but should not make a data-only preset require approval
        .filter(|reference| explicit_slots.contains(&reference.slot))
        .map(|reference| ImportedExecCommand {
            slot: reference.slot,
            command: reference.command.display_lossy(),
        })
        .collect()
}

fn collect_known_explicit_exec_slots(document: &Value) -> HashSet<String> {
    let mut slots = HashSet::new();
    let Some(widgets) = document.get("widgets").and_then(Value::as_table) else {
        return slots;
    };

    // Slider commands live in fixed tables rather than user-defined plugin namespaces
    for slider_name in ["volume", "brightness"] {
        let Some(slider) = widgets.get(slider_name).and_then(Value::as_table) else {
            continue;
        };
        collect_present_table_fields(
            slider,
            &format!("widgets.{slider_name}"),
            &["get_cmd", "set_cmd", "toggle_cmd", "watch_cmd"],
            &mut slots,
        );
    }

    collect_present_widget_fields(
        widgets,
        "toggles",
        &["state_cmd", "toggle_cmd", "on_cmd", "off_cmd", "watch_cmd"],
        &mut slots,
    );
    collect_present_widget_fields(widgets, "stats", &["cmd"], &mut slots);
    collect_present_plugin_fields(widgets, "stats", &mut slots);
    collect_present_widget_fields(widgets, "cards", &["cmd"], &mut slots);
    collect_present_plugin_fields(widgets, "cards", &mut slots);
    slots
}

fn collect_present_widget_fields(
    widgets: &toml::Table,
    collection_name: &str,
    command_fields: &[&str],
    slots: &mut HashSet<String>,
) {
    let Some(items) = widgets.get(collection_name).and_then(Value::as_array) else {
        return;
    };

    for (index, item) in items.iter().enumerate() {
        let Some(table) = item.as_table() else {
            continue;
        };
        let base = format!("widgets.{collection_name}[{index}]");
        collect_present_table_fields(table, &base, command_fields, slots);
    }
}

fn collect_present_plugin_fields(
    widgets: &toml::Table,
    collection_name: &str,
    slots: &mut HashSet<String>,
) {
    let Some(items) = widgets.get(collection_name).and_then(Value::as_array) else {
        return;
    };

    for (index, item) in items.iter().enumerate() {
        if item
            .get("plugin")
            .and_then(Value::as_table)
            .is_some_and(|plugin| plugin.contains_key("command"))
        {
            slots.insert(format!("widgets.{collection_name}[{index}].plugin.command"));
        }
    }
}

fn collect_present_table_fields(
    table: &toml::Table,
    base: &str,
    fields: &[&str],
    slots: &mut HashSet<String>,
) {
    for field in fields {
        // Presence is enough here because typed parsing already checked the value type
        if table.contains_key(*field) {
            slots.insert(format!("{base}.{field}"));
        }
    }
}
