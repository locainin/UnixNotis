//! Common startup checks for the two GTK applications

use std::env;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use tracing::info;
use tracing_subscriber::EnvFilter;
use unixnotis_core::{log_config_diagnostics, util, Config, ThemePaths};

/// Load the selected UI configuration before creating GTK windows
///
/// # Errors
///
/// Returns an error for invalid configuration, unusable paths or a missing Wayland session
pub fn prepare_ui(cli_path: Option<&Path>) -> Result<(Config, PathBuf, ThemePaths)> {
    let explicit =
        util::resolve_config_override_path(cli_path, env::var_os(util::CONFIG_PATH_ENV).as_deref());
    let startup = Config::load_for_startup(explicit).context("load config")?;
    let config = startup.report.config;
    // Logging depends on the selected config, so replay its diagnostics after initialization
    init_tracing(&config);
    log_config_diagnostics(&startup.report.diagnostics);
    info!(
        config_source = startup.source.label(),
        "UI configuration loaded"
    );
    if util::diagnostic_mode() {
        info!(
            limit = util::log_limit(),
            "diagnostic logging enabled (snippets capped; newlines stripped)"
        );
    }
    if !is_wayland_session() {
        bail!("Wayland session not detected; UI requires Wayland");
    }
    let base = Config::config_dir_for_path(&startup.path).context("resolve config dir")?;
    let theme = config.resolve_theme_paths_from(&base);
    Ok((config, startup.path, theme))
}

fn init_tracing(config: &Config) {
    let (filter, env_warning) = match EnvFilter::try_from_default_env() {
        Ok(filter) => (filter, None),
        Err(err) => {
            let env_warning = if env::var("RUST_LOG").is_ok() {
                Some(format!(
                    "invalid RUST_LOG value: {err}; falling back to config log_level"
                ))
            } else {
                None
            };
            let configured = config.general.log_level.as_deref().unwrap_or("info");
            let filter = EnvFilter::try_new(configured).unwrap_or_else(|err| {
                // Bad config should fall back to a safe default instead of crashing
                eprintln!(
                    "UnixNotis UI: invalid log level '{configured}': {err}; falling back to info"
                );
                EnvFilter::new("info")
            });
            (filter, env_warning)
        }
    };
    if let Err(err) = tracing_subscriber::fmt().with_env_filter(filter).try_init() {
        eprintln!("UnixNotis UI: tracing initialization skipped: {err}");
    }
    if let Some(message) = env_warning {
        tracing::warn!("{message}");
    }
}

fn is_wayland_session() -> bool {
    if let Ok(session_type) = env::var("XDG_SESSION_TYPE") {
        if session_type.eq_ignore_ascii_case("wayland") {
            return true;
        }
    }
    env::var("WAYLAND_DISPLAY").is_ok()
}
