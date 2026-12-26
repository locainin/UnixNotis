//! Local config editing tools share the runtime parser and never start a session

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::Subcommand;
use unixnotis_core::{
    filesystem::{create_directory_all, write_file_if_missing},
    render_default_config_toml, render_starter_config_toml,
    util::sanitize_log_value,
    Config, ConfigDiagnosticKind, DEFAULT_SCRIPTS,
};

use crate::{
    config_path::resolve_config_path,
    output::{write_stderr, write_stdout},
};

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Create a new config.toml with missing stock stylesheets and widget helpers
    Init {
        /// Write all stock settings
        #[arg(long)]
        full: bool,
        /// Choose a destination instead of the active config path
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
    },
    /// Print a starter file to stdout without writing to disk
    Example {
        /// Print all stock settings
        #[arg(long)]
        full: bool,
    },
    /// Check TOML and report ignored keys and runtime adjustments
    Check {
        /// Check a specific file instead of the active config
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
    },
}

fn example(full: bool) -> Result<String> {
    if full {
        render_default_config_toml(&Config::default())
    } else {
        render_starter_config_toml()
    }
}

pub fn run(command: ConfigCommand) -> Result<()> {
    match command {
        ConfigCommand::Example { full } => write_stdout(&example(full)?),
        ConfigCommand::Init { config, full } => {
            let (path, _) = resolve_config_path(config)?;
            let text = example(full)?;
            let directory = Config::config_dir_for_path(&path)?;
            create_directory_all(&directory, 0o700)
                .with_context(|| format!("create {}", directory.display()))?;
            // A standalone TOML file can live in an unrelated directory
            if path.file_name().is_some_and(|name| name == "config.toml")
                && matches!(path.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
            {
                provision_profile(&directory)?;
            }
            // Publish the config last so a watcher never sees it before the supporting files
            if !write_file_if_missing(&path, text.as_bytes(), 0o600)
                .with_context(|| format!("create {}", path.display()))?
            {
                bail!(
                    "{} already exists. Use `noticenterctl config example` to view defaults",
                    path.display()
                );
            }
            write_stdout(&format!(
                "Created {}\n",
                sanitize_log_value(&path.to_string_lossy(), 4096)
            ))
        }
        ConfigCommand::Check { config } => {
            let (path, _) = resolve_config_path(config)?;
            // Checking an absent file must never report success for the built-in defaults
            let report = Config::load_from_path_with_report(&path)
                .with_context(|| format!("check {}", path.display()))?;
            let warnings = print_diagnostics(report.diagnostics)?;
            // Auto-detected backend changes are normal on a different machine
            if warnings > 0 {
                bail!("configuration has {warnings} warning(s)");
            }
            write_stdout(&format!(
                "Valid configuration: {}\n",
                sanitize_log_value(&path.to_string_lossy(), 4096)
            ))
        }
    }
}

fn provision_profile(directory: &Path) -> Result<()> {
    let theme = Config::default().resolve_theme_paths_from(directory);
    for (path, css) in theme.into_layers() {
        write_file_if_missing(&path, css.as_bytes(), 0o644)
            .with_context(|| format!("create {}", path.display()))?;
    }
    // Init must preserve both the contents and permissions of existing user scripts
    for script in DEFAULT_SCRIPTS {
        let path = directory.join(script.relative_path);
        write_file_if_missing(&path, script.contents.as_bytes(), 0o755)
            .with_context(|| format!("create {}", path.display()))?;
    }
    Ok(())
}

// Config checks fail on ignored keys while CSS checks still report all independent layers
pub fn print_diagnostics(diagnostics: Vec<unixnotis_core::ConfigDiagnostic>) -> Result<usize> {
    let mut warnings = 0;
    for diagnostic in diagnostics {
        let kind = match diagnostic.kind {
            ConfigDiagnosticKind::Warning => {
                warnings += 1;
                "warning"
            }
            ConfigDiagnosticKind::Adjustment => "adjusted",
            ConfigDiagnosticKind::Note => "note",
        };
        let key = diagnostic.path.as_deref().unwrap_or("config");
        let change = match (diagnostic.original, diagnostic.effective) {
            (Some(from), Some(to)) => format!(" ({from} -> {to})"),
            _ => String::new(),
        };
        let message = format!("{kind}: {key}: {}{change}", diagnostic.message);
        write_stderr(&format!("{}\n", sanitize_log_value(&message, 512)))?;
    }
    Ok(warnings)
}
