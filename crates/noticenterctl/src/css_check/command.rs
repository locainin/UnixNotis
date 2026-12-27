use std::path::Path;

use anyhow::{anyhow, Context, Result};
use unixnotis_core::ConfigLoadReport;

use crate::config_path::{
    load_active_report, missing_explicit_file, resolve_config_path, ConfigPathSource,
};

use super::build_report;
use super::report::render_css_check_report_for_stdout;

/// Run CSS validation against the active `UnixNotis` configuration
///
/// # Errors
///
/// Returns an error when configuration loading fails, report building fails, or CSS parsing
/// reports an objective error
pub fn run(requested_path: Option<std::path::PathBuf>) -> Result<()> {
    // An explicit command path must outrank the environment and normal default location
    let (config_path, source) =
        resolve_config_path(requested_path).context("resolve config path")?;
    let loaded = load_config_for_path(&config_path, source)?;
    crate::config::print_diagnostics(loaded.diagnostics)?;
    let report = build_report(&config_path, &loaded.config)?;
    let parse_error_count = report.error_count();

    // Keep the complete report visible even when its final status is an error
    crate::output::write_stdout(&format!(
        "{}\n",
        render_css_check_report_for_stdout(&report)
    ))?;

    if parse_error_count > 0 {
        return Err(anyhow!("css-check found {parse_error_count} error(s)"));
    }
    Ok(())
}

fn load_config_for_path(config_path: &Path, source: ConfigPathSource) -> Result<ConfigLoadReport> {
    load_active_report(config_path, source)
        .map(|(report, _)| report)
        .with_context(|| {
            if missing_explicit_file(config_path, source) {
                format!(
                    "explicit configuration file does not exist: {}",
                    config_path.display()
                )
            } else {
                format!("load active config {}", config_path.display())
            }
        })
}

#[cfg(test)]
#[path = "tests/command.rs"]
mod tests;
