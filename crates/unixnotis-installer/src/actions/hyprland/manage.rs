//! Hyprland bootstrap flow for install and uninstall

use std::fs;
use std::path::{Path, PathBuf};

use super::super::{log_line, ActionContext};
use super::block::{strip_hyprland_bootstrap_block, HyprlandStripResult};
use super::detect::{has_startup_command, hyprland_startup_line};
use super::paths::{
    existing_hyprland_config_targets, hyprland_config_target, HyprlandConfigSyntax,
};
use super::write_target::resolve_hyprland_write_path;
use crate::paths::format_with_home;
use crate::service_manager::contract::shell_quote_path;
use crate::write_target::reject_unsafe_write_target;
use unixnotis_core::filesystem::write_file_atomic_preserving_mode;

pub(in crate::actions) fn ensure_hyprland_autostart(ctx: &mut ActionContext) {
    // Resolve the active top-level config before deciding which syntax to write
    let target = match hyprland_config_target() {
        Ok(target) => target,
        Err(err) => {
            log_line(ctx, format!("Warning: {err}"));
            return;
        }
    };
    let hypr_config = target.path;
    if !hypr_config.exists() {
        log_line(
            ctx,
            format!(
                "Hyprland config not found at {}; skipping env bootstrap",
                format_with_home(&hypr_config)
            ),
        );
        return;
    }

    let Some((write_path, strip_result)) = read_hyprland_config(ctx, &hypr_config) else {
        return;
    };
    let stripped = strip_result.stripped;
    let block_found = strip_result.block_found;

    // Add only the line that is still missing from the live config
    let mut additions = Vec::new();
    // User-managed lines outside the installer block stay untouched
    for command in ctx.paths.service.hyprland_startup_commands() {
        if has_startup_command(&stripped, &command) {
            continue;
        }
        // Match manual commands first, then anchor the managed helper outside the shell PATH
        let bin = shell_quote_path(&ctx.paths.bin_dir);
        additions.push(hyprland_startup_line(
            target.syntax,
            &format!("{bin}/{command}"),
        ));
    }

    if additions.is_empty() {
        // If the live file already has everything, drop stale managed blocks and stop
        if block_found {
            if let Err(err) =
                write_file_atomic_preserving_mode(&write_path, stripped.as_bytes(), 0o644)
            {
                log_line(
                    ctx,
                    format!("Warning: failed to update Hyprland config: {err}"),
                );
            } else {
                log_line(
                    ctx,
                    format!(
                        "Removed redundant UnixNotis bootstrap from {}",
                        format_with_home(&hypr_config)
                    ),
                );
            }
        }
        log_line(ctx, "Hyprland config already includes UnixNotis env sync");
        return;
    }

    write_hyprland_bootstrap(
        ctx,
        &write_path,
        &hypr_config,
        target.syntax,
        &additions,
        stripped,
    );
}

fn write_hyprland_bootstrap(
    ctx: &mut ActionContext,
    write_path: &Path,
    hypr_config: &Path,
    syntax: HyprlandConfigSyntax,
    additions: &[String],
    mut updated_contents: String,
) {
    // Keep publication in one helper so the discovery path remains easy to audit
    if !updated_contents.ends_with('\n') {
        updated_contents.push('\n');
    }
    updated_contents.push_str(&super::block::render_hyprland_bootstrap_block(
        syntax, additions,
    ));

    if let Err(err) =
        write_file_atomic_preserving_mode(write_path, updated_contents.as_bytes(), 0o644)
    {
        log_line(
            ctx,
            format!("Warning: failed to update Hyprland config: {err}"),
        );
    } else {
        log_line(
            ctx,
            format!(
                "Updated Hyprland config at {}",
                format_with_home(hypr_config)
            ),
        );
    }
}

fn read_hyprland_config(
    ctx: &mut ActionContext,
    display_path: &Path,
) -> Option<(PathBuf, HyprlandStripResult)> {
    // Install and uninstall must validate the same resolved target before reading it
    let write_path = resolve_hyprland_write_path(display_path)
        .and_then(|path| {
            reject_unsafe_write_target(&path)?;
            Ok(path)
        })
        .inspect_err(|err| {
            log_line(
                ctx,
                format!("Warning: failed to update Hyprland config: {err}"),
            );
        })
        .ok()?;
    let contents = fs::read_to_string(&write_path)
        .inspect_err(|err| {
            log_line(
                ctx,
                format!(
                    "Warning: failed to read {}: {err}",
                    format_with_home(display_path)
                ),
            );
        })
        .ok()?;
    let Some(result) = strip_hyprland_bootstrap_block(&contents) else {
        log_line(
            ctx,
            format!(
                "Warning: malformed UnixNotis bootstrap block in {}, leaving file unchanged",
                format_with_home(display_path)
            ),
        );
        return None;
    };
    Some((write_path, result))
}

pub(in crate::actions) fn remove_hyprland_autostart(ctx: &mut ActionContext) {
    // Remove only the managed block so user edits outside it stay intact
    let targets = match existing_hyprland_config_targets() {
        Ok(targets) => targets,
        Err(err) => {
            log_line(ctx, format!("Warning: {err}"));
            return;
        }
    };

    for target in targets {
        // Cleanup is best-effort per file so one broken config does not block the other format
        let hypr_config = target.path;
        let Some((write_path, strip_result)) = read_hyprland_config(ctx, &hypr_config) else {
            continue;
        };
        if !strip_result.block_found {
            continue;
        }

        if let Err(err) =
            write_file_atomic_preserving_mode(&write_path, strip_result.stripped.as_bytes(), 0o644)
        {
            log_line(
                ctx,
                format!("Warning: failed to update Hyprland config: {err}"),
            );
        } else {
            log_line(
                ctx,
                format!(
                    "Removed UnixNotis bootstrap from {}",
                    format_with_home(&hypr_config)
                ),
            );
        }
    }
}
