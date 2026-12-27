//! File walking and display-path helpers for css-check

use crate::preset::css_asset_refs::has_css_extension;
use anyhow::{Context, Result};
use rustix::fs::{open, Mode, OFlags};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use unixnotis_core::MAX_CSS_FILE_BYTES;

// Static checks and the GTK cache key share one bounded read per stylesheet
pub(super) struct Stylesheet {
    pub path: PathBuf,
    pub text: String,
    pub metadata: fs::Metadata,
}

impl Stylesheet {
    pub fn read(path: &Path) -> Result<Self> {
        // Nonblocking opens make special files fail safely instead of freezing diagnostics
        let fd = open(path, OFlags::CLOEXEC.union(OFlags::NONBLOCK), Mode::empty())
            .with_context(|| format!("open CSS file {}", path.display()))?;
        let mut file = fs::File::from(fd);
        let metadata = file
            .metadata()
            .with_context(|| format!("inspect CSS file {}", path.display()))?;
        if !metadata.is_file() {
            anyhow::bail!("CSS path is not a regular file: {}", path.display());
        }
        if metadata.len() > MAX_CSS_FILE_BYTES {
            anyhow::bail!(
                "CSS file exceeds {MAX_CSS_FILE_BYTES} bytes: {}",
                path.display()
            );
        }

        // The metadata length is only a reserve hint because the file may still change while read
        let reserve =
            usize::try_from(metadata.len()).context("CSS file size does not fit in memory")?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(reserve)
            .context("reserve memory for CSS file")?;
        file.by_ref()
            .take(MAX_CSS_FILE_BYTES.saturating_add(1))
            .read_to_end(&mut bytes)
            .with_context(|| format!("read CSS file {}", path.display()))?;
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if size > MAX_CSS_FILE_BYTES {
            anyhow::bail!(
                "CSS file grew beyond {MAX_CSS_FILE_BYTES} bytes: {}",
                path.display()
            );
        }

        let text = String::from_utf8(bytes)
            .with_context(|| format!("CSS file is not valid UTF-8: {}", path.display()))?;
        Ok(Self {
            path: path.to_owned(),
            text,
            metadata,
        })
    }
}

pub(super) fn collect_css_files(root: &Path) -> Result<(PathBuf, Vec<PathBuf>)> {
    // Canonical root keeps symlink checks stable
    let canonical_root = fs::canonicalize(root)
        .with_context(|| format!("resolve config directory {}", root.display()))?;
    let mut visited: HashSet<PathBuf> = HashSet::new();
    visited.insert(canonical_root.clone());

    // Depth-first walk is enough here and keeps memory small
    let mut stack = vec![canonical_root.clone()];
    let mut results = Vec::new();
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir)
            .with_context(|| format!("read config directory {}", dir.display()))?;
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            let file_type = entry.file_type()?;
            if file_type.is_dir() || (file_type.is_symlink() && path.is_dir()) {
                if is_backup_dir(&path) {
                    continue;
                }
                // Traverse only resolved directories inside the root, once per target
                let Ok(canonical) = fs::canonicalize(&path) else {
                    continue;
                };
                if canonical.starts_with(&canonical_root) && visited.insert(canonical.clone()) {
                    stack.push(canonical);
                }
            } else if has_css_extension(&path) {
                // Ordinary files already have a canonical parent from the directory walk
                results.push(if file_type.is_symlink() {
                    fs::canonicalize(&path).unwrap_or(path)
                } else {
                    path
                });
            }
        }
    }
    results.sort();
    results.dedup();
    Ok((canonical_root, results))
}

fn is_backup_dir(path: &Path) -> bool {
    // Backup folders use the Backup-YYYY-MM-DD name shape
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with("Backup-"))
}

pub(super) fn display_config_root(config_dir: &Path) -> String {
    // Show env-rooted paths when possible so output is stable across machines
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            if path.is_absolute() && config_dir == path.join("unixnotis") {
                return "$XDG_CONFIG_HOME/unixnotis".to_string();
            }
        }
    }

    if let Ok(home) = env::var("HOME") {
        let path = PathBuf::from(home).join(".config").join("unixnotis");
        if config_dir == path {
            return "$HOME/.config/unixnotis".to_string();
        }
    }

    config_dir.display().to_string()
}

pub(super) fn format_display_path(config_dir: &Path, display_root: &str, path: &Path) -> String {
    // Trim the absolute config prefix when the file lives under it
    if let Ok(relative) = path.strip_prefix(config_dir) {
        if relative.as_os_str().is_empty() {
            return display_root.to_string();
        }
        return format!("{}/{}", display_root, relative.display());
    }

    path.display().to_string()
}
