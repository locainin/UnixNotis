//! Center application entrypoint and GTK initialization

#![expect(
    clippy::assigning_clones,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::default_trait_access,
    clippy::future_not_send,
    clippy::items_after_statements,
    clippy::iter_with_drain,
    clippy::literal_string_with_formatting_args,
    clippy::manual_let_else,
    clippy::match_same_arms,
    clippy::needless_pass_by_ref_mut,
    clippy::needless_pass_by_value,
    clippy::option_if_let_else,
    clippy::or_fun_call,
    clippy::redundant_locals,
    clippy::ref_option,
    clippy::struct_excessive_bools,
    clippy::struct_field_names,
    clippy::too_many_lines,
    clippy::unused_self,
    clippy::useless_let_if_seq,
    reason = "reviewed GTK ownership, pixel conversion, callback, and state-container boundaries require stable signatures and main-thread futures"
)]

use anyhow::{Context, Result};
use clap::Parser;
use tracing::info;
use unixnotis_core::Config;

mod control;
mod diagnostics;
mod media;
mod runtime;
#[cfg(test)]
#[path = "tests/support/mod.rs"]
mod test_support;
mod ui;

#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Args {
    /// Path to config.toml
    #[arg(long)]
    config: Option<std::path::PathBuf>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let (config, config_path, theme_paths) = unixnotis_ui::prepare_ui(args.config.as_deref())?;
    // Theme paths are read-only at startup; missing files use the embedded layer fallback
    // Built-in defaults can run without the installer, so helper scripts are owned here too
    Config::ensure_default_scripts_in(&theme_paths.base_dir).context("ensure default scripts")?;

    info!("center startup checks passed");
    runtime::run_center(config, config_path, theme_paths);
    Ok(())
}
