//! Shared CSS-check report construction

use anyhow::{anyhow, Context, Result};
use std::path::Path;
use unixnotis_core::{build_theme_css, Config};

use super::cache::validate_css_parse_files;
use super::files::{display_config_root, format_display_path, Stylesheet};
use super::geometry::{
    collect_custom_property_scopes, collect_geometry_from_contents_with_properties, GeometryModel,
};
use super::lint::lint_css_contents_with_properties;
use super::report::{CssCheckCategory, CssCheckDiagnostic, CssCheckReport};
use super::runtime::panel_width_floor_warning;
use super::theme::{check_assets, collect_css_check_inputs_from};

pub fn build_report(config_path: &Path, config: &Config) -> Result<CssCheckReport> {
    build_report_with_parser(config_path, config, validate_css_parse_files)
}

fn build_report_with_parser(
    config_path: &Path,
    config: &Config,
    parse_files: impl FnOnce(&mut [Stylesheet], &Path, &str) -> Result<Vec<CssCheckDiagnostic>>,
) -> Result<CssCheckReport> {
    // The supplied config path controls relative theme and asset resolution
    let config_dir =
        Config::config_dir_for_path(config_path).context("resolve config directory")?;
    let display_root = display_config_root(&config_dir);
    if !config_dir.exists() {
        // A missing root cannot produce meaningful relative theme diagnostics
        return Err(anyhow!("config directory not found: {display_root}"));
    }
    if !config_dir.is_dir() {
        return Err(anyhow!("config path is not a directory: {display_root}"));
    }

    let mut inputs =
        collect_css_check_inputs_from(&config_dir, &display_root, config_path, config)?;
    let config_display = format_display_path(&config_dir, &display_root, config_path);
    if let Some(message) = panel_width_floor_warning(config) {
        inputs.diagnostics.push(CssCheckDiagnostic::warning(
            CssCheckCategory::Runtime,
            config_display.clone(),
            message,
        ));
    }
    if !inputs.files.is_empty() {
        // GTK can race an editor save. Use the cache validator's final capture for all text checks
        inputs
            .diagnostics
            .extend(parse_files(&mut inputs.files, &config_dir, &display_root)?);
        check_assets(&mut inputs, &config_dir, &display_root)?;
        let diagnostics = &mut inputs.diagnostics;
        // CSS variables can be defined in one layer and consumed in another
        let mut properties = collect_custom_property_scopes(&build_theme_css(&config.theme));
        for sheet in &inputs.files {
            properties.extend(&sheet.text);
        }

        let mut model = GeometryModel::default();
        for sheet in &inputs.files {
            let path = format_display_path(&config_dir, &display_root, &sheet.path);
            for finding in lint_css_contents_with_properties(&sheet.text, &properties) {
                diagnostics.push(CssCheckDiagnostic::warning_at(
                    CssCheckCategory::Lint,
                    path.clone(),
                    finding.line,
                    finding.column,
                    finding.message,
                ));
            }
            for warning in
                collect_geometry_from_contents_with_properties(&sheet.text, &properties, &mut model)
            {
                diagnostics.push(CssCheckDiagnostic::warning(
                    CssCheckCategory::Geometry,
                    path.clone(),
                    warning,
                ));
            }
        }
        for warning in model.finalize_warnings(config) {
            diagnostics.push(CssCheckDiagnostic::warning(
                CssCheckCategory::Geometry,
                config_display.clone(),
                warning,
            ));
        }
    }

    Ok(CssCheckReport {
        display_root,
        checked_files: inputs.files.len(),
        active_files: inputs.active_files,
        notes: inputs.notes,
        diagnostics: inputs.diagnostics,
    })
}

#[cfg(test)]
#[path = "tests/builder.rs"]
mod tests;
