//! File watcher helpers for CSS and config hot reload

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Weak};
use std::thread;
use std::time::{Duration, Instant};

use notify::{event::EventKind, Event, RecommendedWatcher, RecursiveMode, Watcher};
use tracing::warn;

use super::imports::stylesheet_paths;

const RELOAD_DEBOUNCE: Duration = Duration::from_millis(150);
const MAX_RELOAD_DEBOUNCE: Duration = Duration::from_millis(500);

pub(super) struct WatchHandle(mpsc::Sender<WatchMessage>);

impl Drop for WatchHandle {
    fn drop(&mut self) {
        // Wake the worker even when the directory is idle or a change is debouncing
        let _ = self.0.send(WatchMessage::Stop);
    }
}

enum WatchMessage {
    File(notify::Result<Event>),
    Stop,
}

pub(super) fn spawn_css_watcher(
    roots: Vec<PathBuf>,
    retry: Weak<AtomicBool>,
    on_reload: impl Fn() + Send + 'static,
) -> notify::Result<WatchHandle> {
    let mut targets = CssTargets {
        retry,
        ..CssTargets::default()
    };
    let (mut watcher, event_tx, event_rx) = new_watcher()?;
    targets.refresh(&mut watcher, &roots)?;
    spawn_reload_worker(
        watcher,
        event_rx,
        targets,
        |event, targets| targets.record_event(event),
        move |watcher, targets| {
            // Subscribe to new imports before GTK reloads the edited root
            if let Err(error) = targets.refresh(watcher, &roots) {
                warn!(?error, "failed to refresh CSS watches");
            }
            on_reload();
        },
        "css",
    )?;
    Ok(WatchHandle(event_tx))
}

#[derive(Default)]
struct CssTargets {
    retry: Weak<AtomicBool>,
    files: HashSet<PathBuf>,
    watched_dirs: HashSet<PathBuf>,
    replaced_dirs: HashSet<PathBuf>,
}

impl CssTargets {
    fn refresh(
        &mut self,
        watcher: &mut RecommendedWatcher,
        roots: &[PathBuf],
    ) -> notify::Result<()> {
        self.files = stylesheet_paths(roots);
        // Watch the closest existing parent until a missing directory is created
        let directories: HashSet<_> = self
            .files
            .iter()
            .filter_map(|file| file.parent()?.ancestors().find(|dir| dir.is_dir()))
            .map(PathBuf::from)
            .collect();
        self.watched_dirs.retain(|dir| {
            if directories.contains(dir) && !self.replaced_dirs.contains(dir) {
                return true;
            }
            // The backend may already have dropped a deleted directory
            let _ = watcher.unwatch(dir);
            false
        });
        self.replaced_dirs.clear();
        let mut last_error = None;
        for dir in directories {
            if self.watched_dirs.contains(&dir) {
                continue;
            }
            match watcher.watch(&dir, RecursiveMode::NonRecursive) {
                Ok(()) => {
                    self.watched_dirs.insert(dir);
                }
                Err(error) => {
                    warn!(?error, "could not register CSS directory");
                    last_error = Some(error);
                }
            }
        }
        // Retry incomplete registrations on the next config load, even with unchanged roots
        if let Some(retry) = self.retry.upgrade() {
            retry.store(last_error.is_some(), Ordering::Relaxed);
        }
        // One inaccessible optional import must not disable every other layer
        if self.watched_dirs.is_empty() {
            if let Some(error) = last_error {
                return Err(error);
            }
        }
        Ok(())
    }

    fn record_event(&mut self, event: &Event) -> bool {
        if !is_reload_event(event) {
            return false;
        }
        // A replacement can reuse the same path while the watch still refers to the old inode
        for path in &event.paths {
            if self.watched_dirs.contains(path) {
                self.replaced_dirs.insert(path.clone());
            }
        }
        // Directory watches catch atomic saves, but a config or unrelated neighbor is not a CSS edit
        event.need_rescan()
            || event
                .paths
                .iter()
                .any(|path| self.files.iter().any(|file| file.starts_with(path)))
    }
}

/// Start a watcher for the active configuration file and emit reload callbacks
///
/// # Errors
///
/// Returns an error when the watcher cannot be created or registered
pub(super) fn start_config_watcher(
    config_path: &Path,
    on_reload: impl Fn() + Send + 'static,
) -> notify::Result<WatchHandle> {
    let config_path = std::path::absolute(config_path)?;
    let parent = config_path
        .parent()
        .ok_or_else(|| notify::Error::generic("config has no parent directory"))?;
    let config_name = config_path.file_name().map(std::ffi::OsStr::to_os_string);
    let (mut watcher, event_tx, event_rx) = new_watcher()?;
    watcher.watch(parent, RecursiveMode::NonRecursive)?;

    spawn_reload_worker(
        watcher,
        event_rx,
        config_name,
        |event, name| event_targets_config(event, name.as_deref()),
        move |_, _| on_reload(),
        "config",
    )?;
    Ok(WatchHandle(event_tx))
}

fn new_watcher() -> notify::Result<(
    RecommendedWatcher,
    mpsc::Sender<WatchMessage>,
    mpsc::Receiver<WatchMessage>,
)> {
    let (event_tx, event_rx) = mpsc::channel();
    let sender = event_tx.clone();
    let watcher = RecommendedWatcher::new(
        move |res| {
            let _ = sender.send(WatchMessage::File(res));
        },
        notify::Config::default(),
    )?;
    Ok((watcher, event_tx, event_rx))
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

fn spawn_reload_worker<T: Send + 'static>(
    mut watcher: RecommendedWatcher,
    event_rx: mpsc::Receiver<WatchMessage>,
    mut targets: T,
    matches: impl Fn(&Event, &mut T) -> bool + Send + 'static,
    mut on_reload: impl FnMut(&mut RecommendedWatcher, &mut T) + Send + 'static,
    label: &'static str,
) -> notify::Result<()> {
    thread::Builder::new().spawn(move || {
        // Block on recv so the idle watcher thread consumes no periodic wakeups
        while let Ok(WatchMessage::File(event)) = event_rx.recv() {
            let Ok(event) = event else {
                warn!(kind = label, ?event, "file watcher reported an error");
                continue;
            };
            let mut is_relevant = |event: &Event| matches(event, &mut targets);
            if !is_relevant(&event) {
                continue;
            }
            // Relevant events extend the quiet window, but never beyond the hard cap
            if !coalesce_relevant_events(
                &event_rx,
                &mut is_relevant,
                label,
                RELOAD_DEBOUNCE,
                MAX_RELOAD_DEBOUNCE,
            ) {
                return;
            }
            on_reload(&mut watcher, &mut targets);
        }
    })?;
    Ok(())
}

fn coalesce_relevant_events(
    event_rx: &mpsc::Receiver<WatchMessage>,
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
            Ok(WatchMessage::File(Ok(event))) => {
                if is_relevant(&event) {
                    quiet_deadline = (Instant::now() + quiet_window).min(max_deadline);
                }
            }
            Ok(WatchMessage::File(Err(error))) => {
                warn!(kind = label, ?error, "file watcher reported an error");
            }
            Err(mpsc::RecvTimeoutError::Timeout) => return true,
            Ok(WatchMessage::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => return false,
        }
    }
}

#[cfg(test)]
#[path = "tests/watch.rs"]
mod tests;
