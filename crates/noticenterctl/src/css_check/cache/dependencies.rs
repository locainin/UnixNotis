use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::super::files::Stylesheet;
use super::model::{CssDependencyState, CssFileIdentity};
use crate::preset::css_asset_refs::{
    classify_file_url, collect_import_dependency_values, CssImportReference, FileUrlClassification,
};

const MAX_CSS_IMPORT_FILES: usize = 256;
const MAX_CSS_IMPORT_DEPTH: usize = 32;
const MAX_CSS_IMPORT_TOTAL_BYTES: u64 = 67_108_864;

pub(super) fn collect_import_dependency_states(
    sheet: &Stylesheet,
    canonical_path: &Path,
) -> Result<Vec<CssDependencyState>> {
    let mut dependencies = BTreeMap::new();
    let mut total_bytes = 0;
    collect_imports(
        sheet,
        canonical_path,
        0,
        &mut dependencies,
        &mut total_bytes,
    )?;
    Ok(dependencies.into_values().collect())
}

fn collect_imports(
    sheet: &Stylesheet,
    root: &Path,
    depth: usize,
    dependencies: &mut BTreeMap<PathBuf, CssDependencyState>,
    total_bytes: &mut u64,
) -> Result<()> {
    for path in imported_css_paths(&sheet.text, &sheet.path)? {
        let key = canonical_or_resolved_path(&path)?;
        // Register each canonical target before descending, including cycles to the root
        if key == root || dependencies.contains_key(&key) {
            continue;
        }
        if dependencies.len() >= MAX_CSS_IMPORT_FILES {
            anyhow::bail!("CSS imports exceed {MAX_CSS_IMPORT_FILES} files");
        }
        if !path.try_exists()? {
            // A future save creating a missing import must invalidate the cached result
            dependencies.insert(
                key.clone(),
                CssDependencyState {
                    path: key,
                    identity: None,
                    content_hash: None,
                },
            );
            continue;
        }
        if depth >= MAX_CSS_IMPORT_DEPTH {
            anyhow::bail!("CSS import depth exceeds {MAX_CSS_IMPORT_DEPTH}");
        }
        // Hash, identify and parse imports from the same descriptor capture
        let child = Stylesheet::read(&path)?;
        let identity = CssFileIdentity::from_metadata(&child.metadata)?;
        *total_bytes = total_bytes
            .checked_add(child.text.len() as u64)
            .filter(|total| *total <= MAX_CSS_IMPORT_TOTAL_BYTES)
            .ok_or_else(|| {
                anyhow::anyhow!("CSS imports exceed {MAX_CSS_IMPORT_TOTAL_BYTES} total bytes")
            })?;
        dependencies.insert(
            key.clone(),
            CssDependencyState {
                path: key,
                identity: Some(identity),
                content_hash: Some(blake3::hash(child.text.as_bytes()).to_hex().to_string()),
            },
        );
        collect_imports(&child, root, depth + 1, dependencies, total_bytes)?;
    }
    Ok(())
}

pub(super) fn imported_css_paths(contents: &str, css_path: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();

    for reference in collect_import_dependency_values(contents)? {
        // Dynamic or escaped imports cannot be resolved safely and are reported elsewhere
        let CssImportReference::Target(target) = reference else {
            continue;
        };
        if let Some(path) = resolve_import_target(css_path, &target) {
            if paths.len() >= MAX_CSS_IMPORT_FILES {
                anyhow::bail!("CSS imports exceed {MAX_CSS_IMPORT_FILES} files");
            }
            paths.push(path);
        }
    }

    Ok(paths)
}

fn resolve_import_target(css_path: &Path, target: &str) -> Option<PathBuf> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("//") || trimmed.starts_with("data:") {
        // Remote and embedded imports are runtime concerns rather than local cache dependencies
        return None;
    }
    match classify_file_url(trimmed) {
        FileUrlClassification::Local(path) => return Some(path),
        FileUrlClassification::NonLocalAuthority | FileUrlClassification::Malformed => return None,
        FileUrlClassification::NotFileUrl => {}
    }
    if trimmed.contains("://") {
        return None;
    }

    let target_path = PathBuf::from(trimmed);
    if target_path.is_absolute() {
        // Absolute local imports are allowed by GTK and still need invalidation tracking
        return Some(target_path);
    }

    css_path.parent().map(|parent| parent.join(target_path))
}

fn canonical_or_resolved_path(path: &Path) -> Result<PathBuf> {
    // Canonical paths merge aliases when the target currently exists
    if let Ok(canonical_path) = fs::canonicalize(path) {
        return Ok(canonical_path);
    }
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    let current_dir = std::env::current_dir().context("resolve current directory for css path")?;
    Ok(current_dir.join(path))
}
