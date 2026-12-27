//! Configured icon asset discovery for portable exports

use std::path::{Path, PathBuf};

use crate::preset::icon_assets::visit_icon_assets;
use anyhow::{Context, Result};
use unixnotis_core::validate_icon_asset_reference;

pub(super) fn collect_existing_icon_assets(
    config_bytes: &[u8],
    config_dir: &Path,
) -> Result<Vec<PathBuf>> {
    let config_text =
        std::str::from_utf8(config_bytes).context("config.toml is not valid UTF-8")?;
    let value = toml::from_str(config_text).context("parse config.toml icon assets")?;
    let mut paths = Vec::new();
    visit_icon_assets(&value, |_slot, asset| {
        // Validate before joining so an icon cannot escape the portable root
        validate_icon_asset_reference(asset)
            .with_context(|| format!("validate configured icon asset {asset}"))?;
        let relative = PathBuf::from(asset);
        if config_dir.join(&relative).is_file() {
            paths.push(relative);
        }
        Ok(())
    })?;
    paths.sort_unstable();
    paths.dedup();
    Ok(paths)
}

#[cfg(test)]
#[path = "tests/assets.rs"]
mod tests;
