//! Bounded configuration loading and parsing
//!
//! Focuses on I/O and filesystem-related helpers for config management

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::config::runtime::{apply_volume_backend, sanitize_config};
use crate::config::schema::deserialize_config;
use crate::{log_config_diagnostics, Config, ConfigLoadReport};

use super::super::diagnostics::{
    adjustment_diagnostics, empty_exact_media_policy_diagnostic, unknown_key_diagnostic,
};
use super::ConfigError;

/// Maximum accepted `config.toml` size before parsing
pub const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// The selected path remains the watch target even when starting without a file
pub struct StartupConfig {
    pub path: PathBuf,
    pub report: ConfigLoadReport,
    pub source: &'static str,
}

impl Config {
    /// Select an explicit file, the normal XDG file, or built-in defaults
    ///
    /// # Errors
    ///
    /// Explicit files and existing default files must be readable and valid
    pub fn load_for_startup(explicit: Option<PathBuf>) -> Result<StartupConfig, ConfigError> {
        if let Some(path) = explicit {
            return Ok(StartupConfig {
                report: Self::load_from_path_with_report(&path)?,
                path,
                source: "custom",
            });
        }
        let path = Self::default_config_path()?;
        // A dangling link is an existing, broken configuration, just like invalid TOML
        let (report, source) = match path.symlink_metadata() {
            Ok(_) => (Self::load_from_path_with_report(&path)?, "default"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                (Self::default().into_report(Vec::new()), "builtin")
            }
            Err(error) => return Err(ConfigError::ReadFailed(error.to_string())),
        };
        Ok(StartupConfig {
            path,
            report,
            source,
        })
    }

    /// Load configuration from a specific path
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be read or its TOML cannot be parsed
    pub fn load_from_path(path: &Path) -> Result<Self, ConfigError> {
        let report = Self::load_from_path_with_report(path)?;
        log_config_diagnostics(&report.diagnostics);
        Ok(report.config)
    }

    /// Load configuration from a specific path with structured diagnostics
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be read or its TOML cannot be parsed
    pub fn load_from_path_with_report(path: &Path) -> Result<ConfigLoadReport, ConfigError> {
        let contents = read_config_bounded(path)?;
        Self::parse_with_report(&contents)
    }

    /// Parse configuration text without reading the filesystem
    ///
    /// # Errors
    ///
    /// Returns an error for oversized input, invalid TOML or incorrect field types
    pub fn parse(contents: &str) -> Result<Self, ConfigError> {
        let report = Self::parse_with_report(contents)?;
        log_config_diagnostics(&report.diagnostics);
        Ok(report.config)
    }

    /// Parse configuration text with structured diagnostics
    ///
    /// # Errors
    ///
    /// Returns an error for oversized input, invalid TOML or incorrect field types
    pub fn parse_with_report(contents: &str) -> Result<ConfigLoadReport, ConfigError> {
        // Presets supply in-memory text that must also be loadable after publication
        check_config_size(contents.len() as u64)?;
        let (config, ignored_keys) =
            deserialize_config(contents).map_err(ConfigError::ParseFailed)?;
        let mut diagnostics = Vec::new();
        diagnostics.extend(empty_exact_media_policy_diagnostic(&config));
        diagnostics.extend(ignored_keys.into_iter().map(unknown_key_diagnostic));
        Ok(config.into_report(diagnostics))
    }

    /// Load configuration from the default XDG config location, if present
    ///
    /// # Errors
    ///
    /// Returns an error when the default location cannot be resolved or an existing config file
    /// cannot be read and parsed
    pub fn load_default() -> Result<Self, ConfigError> {
        let report = Self::load_default_with_report()?;
        log_config_diagnostics(&report.diagnostics);
        Ok(report.config)
    }

    /// Load default configuration with structured diagnostics
    ///
    /// # Errors
    ///
    /// Returns an error when the default location cannot be resolved or read
    pub fn load_default_with_report() -> Result<ConfigLoadReport, ConfigError> {
        Ok(Self::load_for_startup(None)?.report)
    }

    fn into_report(mut self, mut diagnostics: Vec<crate::ConfigDiagnostic>) -> ConfigLoadReport {
        let before = self.clone();
        apply_volume_backend(&mut self.widgets.volume);
        sanitize_config(&mut self);
        diagnostics.extend(adjustment_diagnostics(&before, &self));
        ConfigLoadReport {
            config: self,
            diagnostics,
        }
    }
}

fn read_config_bounded(path: &Path) -> Result<String, ConfigError> {
    // Opening first keeps metadata and reads tied to the same filesystem object
    let file = File::open(path).map_err(|err| ConfigError::ReadFailed(err.to_string()))?;
    let initial_size = file
        .metadata()
        .map_err(|err| ConfigError::ReadFailed(err.to_string()))?
        .len();
    read_config_contents(file, initial_size)
}

const fn check_config_size(size: u64) -> Result<(), ConfigError> {
    if size > MAX_CONFIG_BYTES {
        return Err(ConfigError::TooLarge {
            size,
            max: MAX_CONFIG_BYTES,
        });
    }
    Ok(())
}

pub(super) fn read_config_contents<R: Read>(
    reader: R,
    initial_size: u64,
) -> Result<String, ConfigError> {
    check_config_size(initial_size)?;
    // The extra byte detects files that grow after metadata is checked
    let mut contents = String::with_capacity(initial_size as usize);
    reader
        .take(MAX_CONFIG_BYTES + 1)
        .read_to_string(&mut contents)
        .map_err(|err| ConfigError::ReadFailed(err.to_string()))?;
    check_config_size(contents.len() as u64)?;
    Ok(contents)
}
