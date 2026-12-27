//! Shared configuration path origin resolution for diagnostic commands

use std::path::{Path, PathBuf};

use unixnotis_core::util::CONFIG_PATH_ENV;
use unixnotis_core::{Config, ConfigError, ConfigLoadReport};

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigPathSource {
    Cli,
    Environment,
    Default,
    Builtin,
}

impl ConfigPathSource {
    pub const fn is_explicit(self) -> bool {
        matches!(self, Self::Cli | Self::Environment)
    }
}

pub fn resolve_config_path(
    requested_path: Option<PathBuf>,
) -> Result<(PathBuf, ConfigPathSource), unixnotis_core::ConfigError> {
    // CLI input outranks environment and default path discovery
    if let Some(path) = requested_path {
        return Ok((path, ConfigPathSource::Cli));
    }

    if let Some(path) = std::env::var_os(CONFIG_PATH_ENV).filter(|path| !path.is_empty()) {
        return Ok((path.into(), ConfigPathSource::Environment));
    }
    Config::default_config_path().map(|path| (path, ConfigPathSource::Default))
}

// Doctor and css-check inspect the runtime selection, including first launch without a file
pub fn load_active_report(
    path: &Path,
    source: ConfigPathSource,
) -> Result<(ConfigLoadReport, ConfigPathSource), ConfigError> {
    if source.is_explicit() {
        return Config::load_from_path_with_report(path).map(|report| (report, source));
    }
    let startup = Config::load_default_at(path.to_owned())?;
    let selected = if startup.source == unixnotis_core::ConfigOrigin::Builtin {
        ConfigPathSource::Builtin
    } else {
        ConfigPathSource::Default
    };
    Ok((startup.report, selected))
}

pub fn missing_explicit_file(path: &Path, source: ConfigPathSource) -> bool {
    source.is_explicit()
        && path
            .symlink_metadata()
            .is_err_and(|err| err.kind() == std::io::ErrorKind::NotFound)
}

#[cfg(test)]
#[path = "tests/config_path.rs"]
mod tests;
