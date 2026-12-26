//! Bundle validation and write-plan preparation

use std::path::Path;

use anyhow::{anyhow, Context, Result};

use super::super::super::archive::{read_bundle, BundleFile};
use super::super::super::css_asset_refs::{
    collect_external_css_asset_refs_from_bundle, ExternalCssAssetRef,
};
use super::super::super::filesystem::ensure_no_symlink_ancestors;
use super::super::super::pathing::{
    parse_except_paths, relative_path_matches_exclusion, validate_preset_bundle_path,
};
use super::super::css_assets::harden_imported_css_assets;
use super::super::review::checks::{review_import_config, ImportedExecContent};
use super::plan::{build_import_plan, ImportPlan};
use unixnotis_core::{
    filesystem::{open_regular_file, read_regular_file_bounded},
    ThemePaths, MAX_CONFIG_BYTES,
};

#[derive(Debug, Clone, Copy, Default)]
pub(in crate::preset) struct ImportTrustPolicy {
    pub(in crate::preset) allow_exec: bool,
    pub(in crate::preset) allow_external_css: bool,
}

pub(in crate::preset) fn prepare_import(
    config_dir: &Path,
    input_path: &Path,
    except: &[String],
    trust_policy: ImportTrustPolicy,
    confirm_external_css_refs: impl FnOnce(&[ExternalCssAssetRef]) -> Result<()>,
    confirm_exec_content: impl FnOnce(&ImportedExecContent, bool) -> Result<()>,
) -> Result<ImportPlan> {
    validate_preset_bundle_path(input_path)?;
    // The whole config-root path must be free of symlink hops before any write plan is built
    ensure_no_symlink_ancestors(config_dir)?;

    let exclusions = parse_except_paths(except)?;
    // A kept-local config.toml means the bundle config never drives post-import theme setup
    let imports_config_toml =
        !relative_path_matches_exclusion(Path::new("config.toml"), &exclusions);
    // Read and validate the full bundle before touching the local config tree
    let mut bundle = read_bundle(input_path).context("read preset bundle for import")?;

    let bundled_config = bundle
        .files
        .iter()
        .find(|file| file.relative_path == Path::new("config.toml"))
        .ok_or_else(|| anyhow!("preset bundle is missing config.toml and cannot be imported"))?;

    // Only the configuration that will be active after import drives review
    let local_bytes;
    let effective_config_bytes = if imports_config_toml {
        &bundled_config.contents
    } else {
        // Read the kept file without creating a missing profile during dry-run
        local_bytes = read_regular_file_bounded(&config_dir.join("config.toml"), MAX_CONFIG_BYTES)
            .context("securely read existing config.toml kept by --except")?;
        &local_bytes
    };

    // Filter the original and transformed bundles alike, including any generated CSS assets
    let included =
        |file: &&BundleFile| !relative_path_matches_exclusion(&file.relative_path, &exclusions);
    let (exec_content, theme) = review_import_config(
        config_dir,
        effective_config_bytes,
        bundle.files.iter().filter(included).collect(),
    )?;
    // Confirm executable content before CSS processing changes the reviewed files
    confirm_exec_content(&exec_content, trust_policy.allow_exec)?;
    drop(exec_content);

    // Local and embedded images become bounded PNG files before GTK can inspect their source bytes
    harden_imported_css_assets(config_dir, &mut bundle.files, &exclusions)?;
    // External references need a deliberate expert flag in addition to any terminal confirmation
    let external_css_refs = collect_external_css_asset_refs_from_bundle(
        config_dir,
        bundle.files.iter().filter(included),
    )?;
    if !external_css_refs.is_empty() && !trust_policy.allow_external_css {
        let details =
            super::super::review::prompts::format_external_css_ref_lines(&external_css_refs);
        return Err(anyhow!(
            "preset import found CSS asset references that leave the UnixNotis config directory or use remote URLs; rerun with --allow-external-css only if those references are trusted\n{}",
            details.join("\n")
        ));
    }
    confirm_external_css_refs(&external_css_refs)?;
    // The write plan is built last so prompts cannot leave behind partial staging state
    let plan = build_import_plan(config_dir, bundle.files, &exclusions)?;
    check_theme_files(&plan, theme)?;
    Ok(plan)
}

fn check_theme_files(plan: &ImportPlan, theme: ThemePaths) -> Result<()> {
    // Partial overlays may rely on local layers. Only count files surviving --except
    for (path, _) in theme.into_layers() {
        // Preserve the configured path. Folding away a missing directory before `..`
        // would claim a planned file is usable even though the loader cannot open it
        if !plan.items.iter().any(|item| item.target_path == path) {
            open_regular_file(&path).with_context(|| {
                format!(
                    "preset needs a readable stylesheet at {}. Include the file or check the destination path",
                    path.display()
                )
            })?;
        }
    }
    Ok(())
}
