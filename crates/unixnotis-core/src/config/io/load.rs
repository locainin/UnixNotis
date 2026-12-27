//! Bounded configuration loading and parsing
//!
//! Focuses on I/O and filesystem-related helpers for config management

use std::io::Read;
use std::path::{Path, PathBuf};

use rustix::fs::{open, Mode, OFlags};

use crate::config::runtime::{apply_volume_backend, sanitize_config};
use crate::config::schema::deserialize_config;
use crate::{log_config_diagnostics, Config, ConfigLoadReport};

use super::super::diagnostics::{
    adjustment_diagnostics, empty_exact_media_policy_diagnostic, unknown_key_diagnostic,
};
use super::ConfigError;

/// Maximum accepted `config.toml` size before parsing
pub const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// Distinguish an explicit selection, a file at the default path and a first launch
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigOrigin {
    Custom,
    Default,
    Builtin,
}

impl ConfigOrigin {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Custom => "custom",
            Self::Default => "default",
            Self::Builtin => "builtin",
        }
    }
}

/// The selected path remains the watch target even when starting without a file
pub struct StartupConfig {
    pub path: PathBuf,
    pub report: ConfigLoadReport,
    pub source: ConfigOrigin,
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
                source: ConfigOrigin::Custom,
            });
        }
        Self::load_default_at(Self::default_config_path()?)
    }

    /// Load an already resolved default path, falling back only for a missing file
    ///
    /// # Errors
    ///
    /// Returns an error for inaccessible paths, broken links or invalid configuration
    pub fn load_default_at(path: PathBuf) -> Result<StartupConfig, ConfigError> {
        // A dangling link is an existing, broken configuration, just like invalid TOML
        let (report, source) = match path.symlink_metadata() {
            Ok(_) => (
                Self::load_from_path_with_report(&path)?,
                ConfigOrigin::Default,
            ),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (
                Self::default().into_report(Vec::new())?,
                ConfigOrigin::Builtin,
            ),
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
        config.into_report(ignored_keys)
    }

    fn into_report(mut self, ignored_keys: Vec<String>) -> Result<ConfigLoadReport, ConfigError> {
        // The typed tree supplies both valid field names and values before runtime adjustments
        let before = toml::Value::try_from(&self);
        let mut diagnostics = Vec::new();
        diagnostics.extend(empty_exact_media_policy_diagnostic(&self));
        diagnostics.extend(
            ignored_keys
                .into_iter()
                .map(|path| unknown_key_diagnostic(path, before.as_ref().ok())),
        );
        sanitize_config(&mut self);
        // Validate the user's layout after widget limits but before host-specific audio detection
        self.widgets
            .validate_rows()
            .map_err(ConfigError::ParseFailed)?;
        apply_volume_backend(&mut self.widgets.volume);
        if !self.widgets.volume.enabled {
            self.widgets.remove_unavailable_volume();
        }
        if let Ok(before) = before {
            diagnostics.extend(adjustment_diagnostics(&before, &self));
        }
        Ok(ConfigLoadReport {
            config: self,
            diagnostics,
        })
    }
}

fn read_config_bounded(path: &Path) -> Result<String, ConfigError> {
    // Profiles can be symlinked. Open nonblocking so a pipe cannot stall startup or GTK reload
    let fd = open(
        path,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY,
        Mode::empty(),
    )
    .map_err(|err| ConfigError::ReadFailed(err.to_string()))?;
    let file = std::fs::File::from(fd);
    let metadata = file
        .metadata()
        .map_err(|err| ConfigError::ReadFailed(err.to_string()))?;
    if !metadata.is_file() {
        return Err(ConfigError::ReadFailed(
            "expected a regular config file".into(),
        ));
    }
    read_config_contents(file, metadata.len())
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
