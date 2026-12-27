//! Configuration and theme path discovery

use std::env;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use tracing::warn;

use crate::util::expand_tilde;
use crate::Config;

use super::ConfigError;

static INVALID_XDG_WARNED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemePaths {
    // Base directory used to resolve relative theme paths
    pub base_dir: PathBuf,
    pub base_css: PathBuf,
    pub popup_css: PathBuf,
    pub panel_css: PathBuf,
    pub widgets_css: PathBuf,
    pub media_css: PathBuf,
}

impl ThemePaths {
    /// Pair each configured file with its matching embedded fallback in load order
    #[must_use]
    pub fn into_layers(self) -> [(PathBuf, &'static str); 5] {
        [
            (self.base_css, crate::DEFAULT_BASE_CSS),
            (self.panel_css, crate::DEFAULT_PANEL_CSS),
            (self.popup_css, crate::DEFAULT_POPUP_CSS),
            (self.widgets_css, crate::DEFAULT_WIDGETS_CSS),
            (self.media_css, crate::DEFAULT_MEDIA_CSS),
        ]
    }
}

impl Config {
    /// Resolve the config directory that should anchor relative theme paths
    ///
    /// # Errors
    ///
    /// Returns an error when a parentless relative path requires the current directory and that
    /// directory cannot be read
    pub fn config_dir_for_path(path: &Path) -> Result<PathBuf, ConfigError> {
        if let Some(parent) = path.parent() {
            // Plain file names report an empty parent, so skip that case
            if !parent.as_os_str().is_empty() {
                return Ok(parent.to_path_buf());
            }
        }
        env::current_dir().map_err(|err| ConfigError::ReadFailed(err.to_string()))
    }

    /// Resolve relative stylesheet paths without accessing the filesystem
    #[must_use]
    pub fn resolve_theme_paths_from(&self, base: &Path) -> ThemePaths {
        ThemePaths {
            base_dir: base.to_path_buf(),
            base_css: Self::resolve_path(base, &self.theme.base_css),
            popup_css: Self::resolve_path(base, &self.theme.popup_css),
            panel_css: Self::resolve_path(base, &self.theme.panel_css),
            widgets_css: Self::resolve_path(base, &self.theme.widgets_css),
            media_css: Self::resolve_path(base, &self.theme.media_css),
        }
    }

    /// Return the default config directory based on XDG or $HOME
    ///
    /// # Errors
    ///
    /// Returns an error when neither a valid absolute `XDG_CONFIG_HOME` nor `HOME` is available
    pub fn default_config_dir() -> Result<PathBuf, ConfigError> {
        if let Some(xdg) = env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
            let path = PathBuf::from(xdg);
            if path.is_absolute() {
                return Ok(path.join("unixnotis"));
            }
            if INVALID_XDG_WARNED
                .compare_exchange(false, true, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
            {
                warn!("invalid XDG_CONFIG_HOME; falling back to $HOME/.config");
            }
        }
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or(ConfigError::MissingHome)?;
        Ok(home.join(".config").join("unixnotis"))
    }

    /// Return the default config file path
    ///
    /// # Errors
    ///
    /// Returns an error when the default config directory cannot be resolved
    pub fn default_config_path() -> Result<PathBuf, ConfigError> {
        Ok(Self::default_config_dir()?.join("config.toml"))
    }

    /// Resolve the environment-selected config file or the normal default file
    ///
    /// # Errors
    ///
    /// Returns an error when no explicit path is set and the default directory cannot resolve
    pub fn active_config_path() -> Result<PathBuf, ConfigError> {
        let configured = crate::util::resolve_config_override_path(
            None,
            env::var_os(crate::util::CONFIG_PATH_ENV).as_deref(),
        );
        configured.map_or_else(Self::default_config_path, Ok)
    }

    fn resolve_path(base: &Path, value: &str) -> PathBuf {
        let path = expand_tilde(value);
        let path = PathBuf::from(path.as_ref());
        if path.is_absolute() {
            path
        } else {
            base.join(path)
        }
    }
}
