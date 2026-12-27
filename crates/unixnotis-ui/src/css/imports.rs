//! Local stylesheet and image dependencies used by the hot reload watcher

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use unixnotis_core::{
    collect_css_import_dependency_values, collect_css_url_values,
    filesystem::read_regular_file_bounded, CssImportReference, MAX_CSS_FILE_BYTES,
};

use super::loader::local_reference_path;

// Keep background discovery bounded even when a theme contains cycles or wide import trees
const MAX_IMPORT_FILES: usize = 256;
const MAX_ASSET_FILES: usize = 256;
const MAX_IMPORT_BYTES: u64 = 64 * 1024 * 1024;

pub(super) fn stylesheet_paths(roots: &[PathBuf]) -> HashSet<PathBuf> {
    // Preserve layer order while counting each shared file once against both limits
    let mut paths = HashSet::new();
    let mut pending = Vec::with_capacity(roots.len());
    for root in roots {
        if paths.insert(root.clone()) {
            pending.push(root.clone());
        }
    }
    let path_limit = paths.len() + MAX_IMPORT_FILES;
    let mut assets = HashSet::new();
    let mut remaining = MAX_IMPORT_BYTES;
    while let Some(sheet) = pending.pop() {
        let Ok(bytes) = read_regular_file_bounded(&sheet, remaining.min(MAX_CSS_FILE_BYTES)) else {
            // Missing files remain watch targets so creating them can repair the theme
            continue;
        };
        remaining -= bytes.len() as u64;
        let Ok(css) = std::str::from_utf8(&bytes) else {
            continue;
        };
        let imports = if css.contains('@') {
            collect_css_import_dependency_values(css).unwrap_or_default()
        } else {
            Vec::new()
        };
        collect_assets(css, &sheet, &imports, &mut assets);
        for import in imports {
            if paths.len() >= path_limit {
                break;
            }
            let CssImportReference::Target(target) = import else {
                continue;
            };
            if let Some(path) = local_reference_path(&target, &sheet) {
                if paths.insert(path.clone()) {
                    pending.push(path);
                }
            }
        }
    }
    paths.extend(assets);
    paths
}

// Track local images without opening them or counting them against the import limit
fn collect_assets(
    css: &str,
    sheet: &Path,
    imports: &[CssImportReference],
    assets: &mut HashSet<PathBuf>,
) {
    if assets.len() >= MAX_ASSET_FILES {
        return;
    }
    let Ok(references) = collect_css_url_values(css) else {
        return;
    };
    // The URL scanner also sees @import url(...). Count those only as stylesheets
    let imported: HashSet<_> = imports
        .iter()
        .filter_map(|import| match import {
            CssImportReference::Target(value) => Some(value.as_str()),
            CssImportReference::Ambiguous => None,
        })
        .collect();
    for reference in references {
        if reference.ambiguous || imported.contains(reference.value.as_str()) {
            continue;
        }
        if let Some(path) = local_reference_path(&reference.value, sheet) {
            assets.insert(path);
            if assets.len() >= MAX_ASSET_FILES {
                break;
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/imports.rs"]
mod tests;
