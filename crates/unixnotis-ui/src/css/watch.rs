//! File watcher helpers for CSS and config hot reload

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use notify::{event::EventKind, Event, RecommendedWatcher, RecursiveMode, Watcher};
use tracing::warn;

use super::CssKind;
use unixnotis_core::ThemePaths;

const RELOAD_DEBOUNCE: Duration = Duration::from_millis(150);
const MAX_RELOAD_DEBOUNCE: Duration = Duration::from_millis(500);

/// Start a watcher for configured CSS directories and emit reload callbacks
///
/// # Errors
///
/// Returns an error when the watcher cannot be created or registered
pub fn start_css_watcher(
    paths: &ThemePaths,
    kind: CssKind,
    on_reload: impl Fn() + Send + 'static,
) -> notify::Result<()> {
    let mut watched_dirs = HashSet::new();
    let css_paths = match kind {
        CssKind::Panel => vec![
            &paths.base_css,
            &paths.panel_css,
            &paths.widgets_css,
            &paths.media_css,
        ],
        CssKind::Popup => vec![&paths.base_css, &paths.popup_css],
    };
    for path in css_paths {
        if let Some(dir) = path.parent() {
            watched_dirs.insert(dir.to_path_buf());
        }
    }

    if watched_dirs.is_empty() {
        return Ok(());
    }

    let (event_tx, event_rx) = mpsc::channel::<notify::Result<Event>>();
    let mut watcher = RecommendedWatcher::new(
        move |res| {
            let _ = event_tx.send(res);
        },
        notify::Config::default(),
    )?;
    for dir in &watched_dirs {
        watcher.watch(dir, RecursiveMode::NonRecursive)?;
    }

    spawn_reload_worker(
        watcher,
        event_rx,
        move |event| event_targets_css(event, &watched_dirs),
        on_reload,
        "css",
    );
    Ok(())
}

/// Start a watcher for the active configuration file and emit reload callbacks
///
/// # Errors
///
/// Returns an error when the watcher cannot be created or registered
pub fn start_config_watcher(
    config_path: &Path,
    on_reload: impl Fn() + Send + 'static,
) -> notify::Result<()> {
    let Some(parent) = config_path.parent().map(PathBuf::from) else {
        return Ok(());
    };
    let config_name = config_path.file_name().map(std::ffi::OsStr::to_os_string);
    let (event_tx, event_rx) = mpsc::channel::<notify::Result<Event>>();
    let mut watcher = RecommendedWatcher::new(
        move |res| {
            let _ = event_tx.send(res);
        },
        notify::Config::default(),
    )?;
    watcher.watch(&parent, RecursiveMode::NonRecursive)?;

    spawn_reload_worker(
        watcher,
        event_rx,
        move |event| event_targets_config(event, config_name.as_deref()),
        on_reload,
        "config",
    );
    Ok(())
}

fn event_targets_config(event: &Event, config_name: Option<&std::ffi::OsStr>) -> bool {
    if !is_reload_event(event) {
        return false;
    }
    // A backend overflow has no reliable path list, so reload the active config as recovery
    if event.need_rescan() {
        return true;
    }
    config_name.is_none_or(|name| {
        event
            .paths
            .iter()
            .any(|path| path.file_name() == Some(name))
    })
}

fn event_targets_css(event: &Event, watched_dirs: &HashSet<PathBuf>) -> bool {
    if !is_reload_event(event) {
        return false;
    }
    // A backend overflow has no reliable path list, so a reload is the safe recovery
    if event.need_rescan() {
        return true;
    }
    event.paths.iter().any(|path| {
        watched_dirs
            .iter()
            .any(|directory| path.starts_with(directory))
    })
}

const fn is_reload_event(event: &Event) -> bool {
    matches!(
        event.kind,
        EventKind::Any
            | EventKind::Create(_)
            | EventKind::Modify(_)
            | EventKind::Remove(_)
            | EventKind::Other
    )
}

fn spawn_reload_worker(
    watcher: RecommendedWatcher,
    event_rx: mpsc::Receiver<notify::Result<Event>>,
    mut is_relevant: impl FnMut(&Event) -> bool + Send + 'static,
    on_reload: impl Fn() + Send + 'static,
    label: &'static str,
) {
    thread::spawn(move || {
        // Moving the watcher into the worker keeps every registration alive
        let _watcher = watcher;
        // Block on recv so the idle watcher thread consumes no periodic wakeups
        while let Ok(event) = event_rx.recv() {
            let Ok(event) = event else {
                warn!(kind = label, ?event, "file watcher reported an error");
                continue;
            };
            if !is_relevant(&event) {
                continue;
            }
            // Relevant events extend the quiet window, but never beyond the hard cap
            if !coalesce_relevant_events(&event_rx, &mut is_relevant, label) {
                return;
            }
            on_reload();
        }
    });
}

fn coalesce_relevant_events(
    event_rx: &mpsc::Receiver<notify::Result<Event>>,
    is_relevant: &mut impl FnMut(&Event) -> bool,
    label: &'static str,
) -> bool {
    coalesce_relevant_events_with_window(
        event_rx,
        is_relevant,
        label,
        RELOAD_DEBOUNCE,
        MAX_RELOAD_DEBOUNCE,
    )
}

fn coalesce_relevant_events_with_window(
    event_rx: &mpsc::Receiver<notify::Result<Event>>,
    is_relevant: &mut impl FnMut(&Event) -> bool,
    label: &'static str,
    quiet_window: Duration,
    max_window: Duration,
) -> bool {
    let started = Instant::now();
    let max_deadline = started + max_window;
    let mut quiet_deadline = started + quiet_window;
    loop {
        let deadline = quiet_deadline.min(max_deadline);
        let wait = deadline.saturating_duration_since(Instant::now());
        if wait.is_zero() {
            return true;
        }
        match event_rx.recv_timeout(wait) {
            Ok(Ok(event)) => {
                if is_relevant(&event) {
                    quiet_deadline = (Instant::now() + quiet_window).min(max_deadline);
                }
            }
            Ok(Err(error)) => warn!(kind = label, ?error, "file watcher reported an error"),
            Err(mpsc::RecvTimeoutError::Timeout) => return true,
            Err(mpsc::RecvTimeoutError::Disconnected) => return false,
        }
    }
}

#[cfg(test)]
#[path = "tests/watch.rs"]
mod tests;
