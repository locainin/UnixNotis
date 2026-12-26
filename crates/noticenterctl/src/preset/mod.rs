//! Local-only preset command entry point
//!
//! Keeps preset export, import, inspect, and archive helpers in one module tree
//! so the local-only share flow stays separate from the D-Bus control path

mod archive;
pub mod command_rules;
mod config_root;
pub mod css_asset_refs;
mod export;
mod filesystem;
mod icon_assets;
mod import;
mod inspect;
mod manifest;
mod pathing;
mod reset;

#[cfg(test)]
mod tests;

use anyhow::Result;
use std::path::Path;

use crate::cli::PresetCommand;

pub fn run_preset(command: PresetCommand) -> Result<()> {
    // Preset commands stay local so sharing configs does not depend on a running daemon
    match command {
        PresetCommand::Export {
            output,
            except,
            force,
        } => export::run_export(Path::new(&output), &except, force),
        PresetCommand::Import {
            input,
            except,
            dry_run,
            allow_exec,
            allow_external_css,
        } => import::run_import(
            Path::new(&input),
            &except,
            dry_run,
            allow_exec,
            allow_external_css,
        ),
        PresetCommand::Inspect { input } => inspect::run_inspect(Path::new(&input)),
        PresetCommand::ResetConfig { yes } => reset::run_reset_config(yes),
    }
}
