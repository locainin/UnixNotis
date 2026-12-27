//! Lifetime of the CSS watch associated with an active theme

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use unixnotis_core::ThemePaths;

use super::imports::stylesheet_paths;
use super::CssKind;
use unixnotis_core::file_watch::{start_css_watcher, WatchHandle};

fn css_roots(paths: &ThemePaths, kind: CssKind) -> notify::Result<Vec<PathBuf>> {
    let css_paths: &[&Path] = match kind {
        CssKind::Panel => &[
            &paths.base_css,
            &paths.panel_css,
            &paths.widgets_css,
            &paths.media_css,
        ],
        CssKind::Popup => &[&paths.base_css, &paths.popup_css],
    };
    // Match the absolute paths emitted by notify, including relative config overrides
    Ok(css_paths
        .iter()
        .map(std::path::absolute)
        .collect::<std::io::Result<Vec<_>>>()?)
}

struct ActiveWatch {
    roots: Vec<PathBuf>,
    retry: Arc<AtomicBool>,
    _handle: WatchHandle,
}

pub(super) struct CssWatch {
    kind: CssKind,
    on_reload: Arc<dyn Fn() + Send + Sync>,
    active: Option<ActiveWatch>,
    // Config stays in place while a theme change replaces only stylesheet watches
    _config: Option<WatchHandle>,
}

impl CssWatch {
    pub(super) fn new(
        kind: CssKind,
        on_reload: impl Fn() + Send + Sync + 'static,
        config: Option<WatchHandle>,
    ) -> Self {
        Self {
            kind,
            on_reload: Arc::new(on_reload),
            active: None,
            _config: config,
        }
    }

    pub(super) fn update(&mut self, paths: &ThemePaths) -> notify::Result<bool> {
        let roots = css_roots(paths, self.kind).inspect_err(|_| self.active = None)?;
        if self
            .active
            .as_ref()
            .is_some_and(|watch| watch.roots == roots && !watch.retry.load(Ordering::Relaxed))
        {
            return Ok(false);
        }
        // Retire the old subscription even on failure. The next accepted config can retry
        self.active = None;
        let on_reload = Arc::clone(&self.on_reload);
        let retry = Arc::new(AtomicBool::new(false));
        let current = Arc::downgrade(&retry);
        let sources = roots.clone();
        let handle = start_css_watcher(
            move || stylesheet_paths(&sources),
            current.clone(),
            move || {
                // A switch can retire a worker while it is already scanning imports
                if current.upgrade().is_some() {
                    on_reload();
                }
            },
        )?;
        self.active = Some(ActiveWatch {
            roots,
            retry,
            _handle: handle,
        });
        Ok(true)
    }
}

#[cfg(test)]
#[path = "tests/subscription.rs"]
mod tests;
