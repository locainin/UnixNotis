//! Own the panel's auto-close callbacks across configuration changes

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gtk::prelude::*;
use unixnotis_core::PanelConfig;

use crate::control::{UiCommand, UiEvent};
use crate::ui::{hyprland, try_send_command};

pub(in crate::ui) struct AutoClose {
    window: gtk::ApplicationWindow,
    // The compositor session is fixed for the lifetime of this window
    socket_path: Option<PathBuf>,
    watcher: Option<glib::JoinHandle<()>>,
    blur: Option<glib::SignalHandlerId>,
}

impl AutoClose {
    pub(in crate::ui) fn new(window: &gtk::ApplicationWindow) -> Self {
        Self {
            window: window.clone(),
            socket_path: hyprland::event_socket_path(),
            watcher: None,
            blur: None,
        }
    }

    pub(in crate::ui) fn apply(
        &mut self,
        config: &PanelConfig,
        command_tx: &tokio::sync::mpsc::Sender<UiCommand>,
        event_tx: &async_channel::Sender<UiEvent>,
        visible: &Arc<AtomicBool>,
    ) {
        if !config.close_on_click_outside {
            self.stop_watcher();
        } else if let Some(path) = &self.socket_path {
            // Keep an established connection across unrelated reloads
            self.watcher.get_or_insert_with(|| {
                hyprland::start_active_window_watcher(path, event_tx.clone(), visible.clone())
            });
        }

        // Blur is an opt-in fallback when no outside-click watcher owns closing
        if !config.close_on_blur || self.watcher.is_some() {
            self.disconnect_blur();
        } else if self.blur.is_none() {
            let visible = visible.clone();
            let command_tx = command_tx.clone();
            self.blur = Some(self.window.connect_is_active_notify(move |window| {
                if visible.load(Ordering::SeqCst) && !window.is_active() {
                    try_send_command(&command_tx, UiCommand::ClosePanel);
                }
            }));
        }
    }

    fn stop_watcher(&mut self) {
        if let Some(task) = self.watcher.take() {
            task.abort();
        }
    }

    fn disconnect_blur(&mut self) {
        if let Some(handler) = self.blur.take() {
            self.window.disconnect(handler);
        }
    }
}

impl Drop for AutoClose {
    fn drop(&mut self) {
        self.stop_watcher();
        self.disconnect_blur();
    }
}

#[cfg(test)]
#[path = "tests/autoclose.rs"]
mod tests;
