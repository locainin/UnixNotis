//! Icon source discovery for notifications
//!
//! Groups desktop icon lookup, themed icon resolution, and image decoding helpers

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gio::prelude::FileExt;
use gtk::gdk;
use gtk::{IconLookupFlags, IconPaintable, TextDirection};
use unixnotis_core::{AttributionStatus, NotificationView};

pub(super) enum IconSource {
    Paintable(IconPaintable),
    RasterPath(PathBuf),
}

pub(super) fn resolve_icon_source(name: &str, size: i32, scale: i32) -> Option<IconSource> {
    // Resolve a themed icon into a GTK paintable at the requested size/scale
    // If the paintable originates from a non-SVG file on disk, we prefer returning the path
    // so the raster decode pipeline can cache + decode off-thread (avoids main-thread spikes)
    let paintable = resolve_icon_paintable(name, size, scale)?;

    // Some paintables are backed by a gio::File (theme icons loaded from disk). If we can get a real
    // filesystem path and it's not SVG, treat it as a raster path source
    if let Some(file) = paintable.file() {
        if let Some(path) = file.path() {
            // Only formats handled by the bounded worker leave GTK's theme paintable path
            if theme_path_uses_worker(&path) {
                return Some(IconSource::RasterPath(path));
            }
        }
    }

    // Fallback: keep the paintable (covers SVGs, non-file paintables, and theme backends)
    Some(IconSource::Paintable(paintable))
}

fn worker_decodes_theme_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "bmp" | "tif" | "tiff" | "webp" | "ico"
            )
        })
}

fn theme_path_uses_worker(path: &Path) -> bool {
    // Theme links stay with GTK while regular raster files use the bounded worker
    worker_decodes_theme_path(path) && !path.is_symlink()
}

fn resolve_icon_paintable(name: &str, size: i32, scale: i32) -> Option<IconPaintable> {
    if name.is_empty() {
        return None;
    }
    let display = gdk::Display::default()?;
    let icon_theme = gtk::IconTheme::for_display(&display);
    let paintable = icon_theme.lookup_icon(
        name,
        &[],
        size,
        scale,
        TextDirection::Ltr,
        IconLookupFlags::empty(),
    );
    if let Some(file) = paintable.file() {
        if let Some(path) = file.path() {
            if is_missing_icon(&path) {
                return None;
            }
        }
    }
    Some(paintable)
}

pub(super) fn collect_icon_candidates(notification: &NotificationView) -> Vec<String> {
    let mut candidates = Vec::with_capacity(12);

    // Presentation claims come first only when attribution is unresolved
    // This keeps a generic daemon badge from hiding a useful bounded app hint
    if notification.attribution.status == AttributionStatus::Unresolved {
        push_claimed_icon_candidates(&mut candidates, notification);
        push_attributed_icon_candidates(&mut candidates, notification);
    } else {
        push_attributed_icon_candidates(&mut candidates, notification);
        push_claimed_icon_candidates(&mut candidates, notification);
    }

    let mut seen = HashSet::new();
    candidates
        .into_iter()
        .filter(|candidate| !candidate.is_empty() && seen.insert(candidate.clone()))
        .collect()
}

fn push_attributed_icon_candidates(candidates: &mut Vec<String>, notification: &NotificationView) {
    let badge_icon = notification.attribution.badge_icon.as_str();
    if !badge_icon.is_empty() {
        candidates.push(badge_icon.to_string());
        if let Some(stripped) = badge_icon.strip_suffix(".desktop") {
            candidates.push(stripped.to_string());
        }
        candidates.push(badge_icon.to_lowercase());
    }

    let desktop_id = notification.attribution.desktop_id.as_str();
    if !desktop_id.is_empty() {
        candidates.push(desktop_id.to_string());
        if let Some(stripped) = desktop_id.strip_suffix(".desktop") {
            candidates.push(stripped.to_string());
        }
        candidates.push(desktop_id.to_lowercase());
    }
}

fn push_claimed_icon_candidates(candidates: &mut Vec<String>, notification: &NotificationView) {
    // A desktop-entry hint stays decorative and never changes attribution
    let claimed_desktop_id = notification.image.claimed_desktop_id.as_str();
    if is_safe_theme_name(claimed_desktop_id) {
        candidates.push(claimed_desktop_id.to_string());
        if let Some(stripped) = claimed_desktop_id.strip_suffix(".desktop") {
            candidates.push(stripped.to_string());
        }
        candidates.push(claimed_desktop_id.to_lowercase());
    }

    let claimed_theme_icon = notification.image.claimed_theme_icon.as_str();
    if is_safe_theme_name(claimed_theme_icon) {
        candidates.push(claimed_theme_icon.to_string());
        candidates.push(claimed_theme_icon.to_lowercase());
    }
}

fn is_safe_theme_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && !value.starts_with('.')
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_')
        })
}

fn is_missing_icon(path: &Path) -> bool {
    // Ignore theme placeholders to avoid rendering missing-icon glyphs
    // Many icon themes provide an "image-missing" asset; treating it as a real icon looks bad
    let Some(stem) = path.file_stem().and_then(|value| value.to_str()) else {
        return false; // Non-UTF8 or missing filename stem; don't classify as missing placeholder.
    };
    stem.starts_with("image-missing")
}

#[cfg(test)]
#[path = "tests/theme.rs"]
mod tests;
