//! File watcher helpers for CSS and config hot reload

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Weak};
use std::thread;
use std::time::{Duration, Instant};

use notify::{event::EventKind, Event, RecommendedWatcher, RecursiveMode, Watcher};
use tracing::warn;

const RELOAD_DEBOUNCE: Duration = Duration::from_millis(150);
const MAX_RELOAD_DEBOUNCE: Duration = Duration::from_millis(500);

/// Drop this handle to stop receiving changes, including pending debounced events
#[must_use]
pub struct WatchHandle(mpsc::Sender<WatchMessage>);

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

enum WatchSource {
    Css(Box<dyn Fn() -> HashSet<PathBuf> + Send>),
    Config(PathBuf),
}

/// Rediscover the active theme's imports and assets on each relevant change
///
/// # Errors
///
/// Returns an error if the watcher cannot start or no directories could be watched
pub fn start_css_watcher(
    paths: impl Fn() -> HashSet<PathBuf> + Send + 'static,
    retry: Weak<AtomicBool>,
    on_reload: impl Fn() + Send + 'static,
) -> notify::Result<WatchHandle> {
    spawn_reload_worker(WatchSource::Css(Box::new(paths)), retry, on_reload)
}

/// Follow the active config even when startup used built-in defaults
///
/// # Errors
///
/// Returns an error if the path is invalid or the watcher cannot start
pub fn start_config_watcher(
    config_path: &Path,
    on_reload: impl Fn() + Send + 'static,
) -> notify::Result<WatchHandle> {
    let path = std::path::absolute(config_path)?;
    if path.file_name().is_none() {
        return Err(notify::Error::generic("config has no file name"));
    }
    spawn_reload_worker(WatchSource::Config(path), Weak::new(), on_reload)
}

#[derive(Default)]
struct WatchTargets {
    retry: Weak<AtomicBool>,
    files: HashSet<PathBuf>,
    watched_dirs: HashSet<PathBuf>,
    replaced_dirs: HashSet<PathBuf>,
    direct_edit: bool,
}

impl WatchTargets {
    fn refresh(
        &mut self,
        watcher: &mut RecommendedWatcher,
        source: &WatchSource,
    ) -> notify::Result<()> {
        match source {
            WatchSource::Css(paths) => self.files = paths(),
            WatchSource::Config(path) => {
                // Watch both the link and its target. Editors can replace either on save
                self.files.clear();
                self.files.insert(path.clone());
                if let Ok(target) = path.canonicalize() {
                    self.files.insert(target);
                } else if let (Some(dir), Ok(target)) = (path.parent(), path.read_link()) {
                    // Keep following a temporarily missing target during a multi-step save
                    self.files.insert(dir.join(target));
                }
            }
        }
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
                    warn!(?error, "could not register watched directory");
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
        // A direct edit includes deletion. Ancestor changes also require a new registration
        let direct =
            event.need_rescan() || event.paths.iter().any(|path| self.files.contains(path));
        self.direct_edit |= direct;
        direct
            || event
                .paths
                .iter()
                .any(|path| self.files.iter().any(|file| file.starts_with(path)))
    }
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
    source: WatchSource,
    retry: Weak<AtomicBool>,
    on_reload: impl Fn() + Send + 'static,
) -> notify::Result<WatchHandle> {
    let mut targets = WatchTargets {
        retry,
        ..WatchTargets::default()
    };
    let label = match &source {
        WatchSource::Css(_) => "css",
        WatchSource::Config(_) => "config",
    };
    let (event_tx, event_rx) = mpsc::channel();
    let sender = event_tx.clone();
    let mut watcher = RecommendedWatcher::new(
        move |res| {
            let _ = sender.send(WatchMessage::File(res));
        },
        notify::Config::default(),
    )?;
    targets.refresh(&mut watcher, &source)?;
    thread::Builder::new().spawn(move || {
        // Block on recv so the idle watcher thread consumes no periodic wakeups
        while let Ok(WatchMessage::File(event)) = event_rx.recv() {
            let Ok(event) = event else {
                warn!(kind = label, ?event, "file watcher reported an error");
                continue;
            };
            let mut is_relevant = |event: &Event| targets.record_event(event);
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
            if let Err(error) = targets.refresh(&mut watcher, &source) {
                warn!(kind = label, ?error, "failed to refresh file watches");
            }
            let direct_edit = std::mem::take(&mut targets.direct_edit);
            if let WatchSource::Config(path) = &source {
                // Check after registration so a first save cannot land between the check
                // and the new watch. A directory alone should not reject built-in defaults
                if !direct_edit && !path.exists() {
                    continue;
                }
            }
            on_reload();
        }
    })?;
    Ok(WatchHandle(event_tx))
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
#[path = "tests/file_watch.rs"]
mod tests;
