use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use unixnotis_core::Config;

use crate::preset::command_rules::{
    collect_host_specific_command_paths, collect_outside_command_paths,
};
use crate::preset::css_asset_refs::{collect_external_css_asset_refs, has_css_extension};

use super::super::files::{collect_css_files, format_display_path, Stylesheet};
use super::super::report::{CssCheckActiveFile, CssCheckCategory, CssCheckDiagnostic};
use super::{theme_targets, CssCheckInputs};

pub(in super::super) fn collect_css_check_inputs_from(
    config_dir: &Path,
    display_root: &str,
    config_path: &Path,
    config: &Config,
) -> Result<CssCheckInputs> {
    let config_display = format_display_path(config_dir, display_root, config_path);

    // css-check should follow the same theme path resolution as the UI
    let targets = theme_targets(config.resolve_theme_paths_from(config_dir));

    // Extra root css files are tracked so the report can explain what was skipped
    let (canonical_root, root_css_files) = collect_css_files(config_dir)?;

    let mut diagnostics = Vec::new();
    let mut notes = Vec::new();
    let mut files = Vec::new();
    let mut active_files = Vec::new();
    let mut duplicate_slots: BTreeMap<_, Vec<&'static str>> = BTreeMap::new();
    let mut outside_root = 0usize;
    let mut non_css_targets = 0usize;

    // Visit higher priorities first so each shared file keeps its strongest provider slot
    for target in targets.into_iter().rev() {
        let display_path = format_display_path(config_dir, display_root, &target.path);
        // Slot activity is reported even when the file later gets skipped or deduped
        active_files.push(CssCheckActiveFile {
            slot_name: target.config_key,
            display_path: display_path.clone(),
        });
        // Keep the configured path for diagnostics, but compare actual file locations
        let resolved = target.path.canonicalize();
        let inside_root = match &resolved {
            Ok(path) => path.starts_with(&canonical_root),
            Err(_) => target.path.starts_with(config_dir),
        };
        if !inside_root {
            // Outside theme files work, but they make the setup less portable
            outside_root += 1;
        }
        if !has_css_extension(&target.path) {
            // The UI still loads these files, so css-check should not skip them
            non_css_targets += 1;
        }

        let slots = duplicate_slots
            .entry(resolved.unwrap_or_else(|_| target.path.clone()))
            .or_default();
        slots.push(target.config_key);
        // Aliased slots share one read and one diagnostic for a bad file
        if slots.len() > 1 {
            continue;
        }
        match Stylesheet::read(&target.path) {
            Ok(sheet) => files.push(sheet),
            Err(error) => {
                let missing = error.chain().any(|cause| {
                    cause.downcast_ref::<rustix::io::Errno>() == Some(&rustix::io::Errno::NOENT)
                });
                let message = if missing {
                    format!("configured {} target is missing", target.slot_name)
                } else {
                    format!("{error:#}")
                };
                diagnostics.push(CssCheckDiagnostic::error(
                    CssCheckCategory::Parse,
                    display_path,
                    None,
                    None,
                    message,
                    None,
                ));
            }
        }
    }

    // Restore provider order for reports and last-write-wins geometry and variables
    active_files.reverse();
    files.reverse();
    diagnostics.reverse();

    // Command diagnostics stay separate from css file diagnostics so the report is easier to read
    let outside_commands = collect_outside_command_paths(config_dir, config);
    let outside_command_paths = outside_commands.len();
    for command in outside_commands {
        diagnostics.push(CssCheckDiagnostic::warning(
            CssCheckCategory::Theme,
            config_display.clone(),
            format!(
                "{} points outside {display_root}; shared presets should keep explicit command paths inside the UnixNotis config directory ({})",
                command.slot, command.command
            ),
        ));
    }

    // Command paths can still leak host-local values even when config.toml stays inside the root
    let host_specific_commands = collect_host_specific_command_paths(config_dir, config);
    let host_specific_command_paths = host_specific_commands.len();
    for command in host_specific_commands {
        diagnostics.push(CssCheckDiagnostic::warning(
            CssCheckCategory::Theme,
            config_display.clone(),
            format!(
                "{} uses a host-local command path inside {display_root}; export should rewrite it before sharing: {}",
                command.slot, command.command
            ),
        ));
    }

    for slots in duplicate_slots.values_mut() {
        if slots.len() < 2 {
            continue;
        }

        slots.sort_unstable();
        // One file loaded into multiple theme slots can look much stronger than expected
        diagnostics.push(CssCheckDiagnostic::warning(
            CssCheckCategory::Theme,
            config_display.clone(),
            format!(
                "{} all resolve to the same file; that stylesheet will be loaded into multiple UnixNotis theme slots",
                slots.join(", ")
            ),
        ));
    }

    let skipped_extra_css = root_css_files
        .iter()
        .filter(|path| !duplicate_slots.contains_key(*path))
        .count();

    if outside_root > 0 {
        notes.push(format!(
            "{outside_root} configured theme file(s) live outside {display_root} and were checked directly"
        ));
        diagnostics.push(CssCheckDiagnostic::warning(
            CssCheckCategory::Theme,
            config_display,
            format!(
                "{outside_root} configured theme file(s) point outside {display_root}; that makes the setup less portable and means those files are loaded from outside the UnixNotis config directory"
            ),
        ));
    }
    if outside_command_paths > 0 {
        notes.push(format!(
            "{outside_command_paths} configured command path(s) point outside {display_root}"
        ));
    }
    if host_specific_command_paths > 0 {
        notes.push(format!(
            "{host_specific_command_paths} configured command path(s) use host-local config-root paths"
        ));
    }

    if non_css_targets > 0 {
        notes.push(format!(
            "{non_css_targets} configured theme file(s) do not end in .css and were checked because config.toml points to them"
        ));
    }
    if skipped_extra_css > 0 {
        notes.push(format!(
            "{skipped_extra_css} extra css file(s) under {display_root} were skipped because config.toml does not reference them"
        ));
    }

    Ok(CssCheckInputs {
        files,
        active_files,
        notes,
        diagnostics,
    })
}

pub(in super::super) fn check_assets(
    inputs: &mut CssCheckInputs,
    config_dir: &Path,
    display_root: &str,
) -> Result<()> {
    let CssCheckInputs {
        files,
        diagnostics,
        notes,
        ..
    } = inputs;
    // CSS can still pull assets from outside the config root
    let external_css_refs = collect_external_css_asset_refs(
        config_dir,
        files.iter().map(|sheet| (&sheet.path, &sheet.text)),
    )?;
    let external_css_asset_refs = external_css_refs.len();
    let remote_css_asset_refs = external_css_refs
        .iter()
        .filter(|asset_ref| asset_ref.reason == "remote url")
        .count();
    let local_external_css_asset_refs = external_css_asset_refs - remote_css_asset_refs;
    for asset_ref in external_css_refs {
        // Asset findings are tied to the css file that referenced them
        let message = format_external_css_asset_ref_message(display_root, &asset_ref);
        diagnostics.push(CssCheckDiagnostic::warning(
            CssCheckCategory::Theme,
            format_display_path(config_dir, display_root, &asset_ref.css_file),
            message,
        ));
    }

    // Keep the live css-check notes aligned with the preset safety prompts
    if local_external_css_asset_refs > 0 {
        notes.push(format!(
            "{local_external_css_asset_refs} css asset reference(s) leave {display_root}"
        ));
    }
    if remote_css_asset_refs > 0 {
        notes.push(format!(
            "{remote_css_asset_refs} css asset reference(s) use remote URLs"
        ));
    }
    Ok(())
}

fn format_external_css_asset_ref_message(
    display_root: &str,
    asset_ref: &crate::preset::css_asset_refs::ExternalCssAssetRef,
) -> String {
    if asset_ref.reason == "remote url" {
        return format!(
            "css asset reference uses a remote URL: {}",
            asset_ref.asset_ref
        );
    }

    // Local-but-external paths should still explain why they escaped the root
    format!(
        "css asset reference leaves {display_root}: {} ({})",
        asset_ref.asset_ref, asset_ref.reason
    )
}
