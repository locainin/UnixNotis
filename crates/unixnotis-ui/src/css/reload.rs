//! Coalesce file changes until GTK starts reading the affected files

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use async_channel::{Sender, TrySendError};

/// One notification represents every save before the next read starts
#[derive(Debug, Clone, Default)]
pub struct PendingReload(Arc<AtomicBool>);

impl PendingReload {
    /// Release the queue slot before reading, so edits during the read can queue again
    pub fn begin(self) {
        self.0.store(false, Ordering::Release);
    }
}

pub(super) fn reload_callback<E: Send + 'static>(
    sender: &Sender<E>,
    event: fn(PendingReload) -> E,
) -> impl Fn() + Send + Sync + 'static {
    let sender = sender.clone();
    let pending = PendingReload::default();
    move || {
        // Claim before publication since a woken receiver can run inside try_send
        if pending.0.swap(true, Ordering::AcqRel) {
            return;
        }
        if let Err(TrySendError::Full(event)) = sender.try_send(event(pending.clone())) {
            // Wait for capacity without holding a watcher thread or running a retry timer
            // Each file source can have at most one outstanding send
            let sender = sender.clone();
            gtk::glib::MainContext::default().spawn(async move {
                let _ = sender.send(event).await;
            });
        }
        // A closed queue belongs to a UI that has already shut down
    }
}

#[cfg(test)]
#[path = "tests/reload.rs"]
mod tests;
