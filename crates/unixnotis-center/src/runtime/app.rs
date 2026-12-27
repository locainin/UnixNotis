//! GTK application activation and background runtime wiring

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use glib::MainContext;
use gtk::prelude::*;
use tracing::{info, warn};
use unixnotis_core::{Config, ThemePaths};
use unixnotis_ui::css;

use crate::{control, media, ui};

const UI_EVENT_QUEUE_CAPACITY: usize = 512;

pub fn run_center(config: Config, config_path: PathBuf, theme_paths: ThemePaths) -> glib::ExitCode {
    let app = gtk::Application::new(Some("com.unixnotis.Center"), Default::default());
    // Activation can fire more than once in one process
    let activation_started = Rc::new(Cell::new(false));

    app.connect_activate(move |app| {
        // Runtime, watcher, and signal-loop ownership is one-shot per process
        if activation_started.replace(true) {
            info!("center activation ignored because runtime is already initialized");
            return;
        }

        let (event_tx, event_rx) = async_channel::bounded(UI_EVENT_QUEUE_CAPACITY);
        let runtime = if let Some(runtime) = build_runtime() {
            Arc::new(runtime)
        } else {
            // A later GTK activation may retry after transient resource pressure
            activation_started.set(false);
            return;
        };

        // Background runtimes own bus connections so broker restarts do not require a new GTK app
        let command_tx = control::start_control_task(runtime.handle(), event_tx.clone());
        let mut css_manager = css::CssManager::new_panel(theme_paths.clone(), config.theme.clone());
        css_manager.watch_files(
            &config_path,
            &event_tx,
            control::UiEvent::CssReload,
            control::UiEvent::ConfigReload,
        );
        let _ = css_manager.apply_to_display();
        let _ = css_manager.reload(css::DEFAULT_CSS);
        let media_handle =
            media::start_media_task(runtime.handle(), config.media.clone(), event_tx.clone());

        let ui = Rc::new(RefCell::new(ui::UiState::new(ui::UiStateInit {
            app: app.clone(),
            config: config.clone(),
            config_path: config_path.clone(),
            command_tx,
            css: css_manager,
            event_tx,
            media_handle,
            runtime,
        })));

        start_ui_event_loop(ui, event_rx);
        info!("unixnotis-center running");
    });

    // Clap already consumed --config, so GTK only needs the program name
    app.run_with_args(&[env!("CARGO_BIN_NAME")])
}

fn build_runtime() -> Option<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        // The center is I/O bound, so two workers avoid an oversized idle pool
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|err| {
            warn!(?err, "failed to initialize async runtime");
            err
        })
        .ok()
}

fn start_ui_event_loop(
    ui: Rc<RefCell<ui::UiState>>,
    event_rx: async_channel::Receiver<control::UiEvent>,
) {
    let rebuild_source: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    MainContext::default().spawn_local(async move {
        while let Ok(event) = event_rx.recv().await {
            let mut state = ui.borrow_mut();
            state.handle_event(event);
            // Draining one batch avoids scheduling repeated GTK work for the same burst
            while let Ok(next_event) = event_rx.try_recv() {
                state.handle_event(next_event);
            }

            // List reconstruction is limited to one visible-panel update per frame
            if state.list_needs_rebuild()
                && state.panel_is_visible()
                && rebuild_source.borrow().is_none()
            {
                let ui_weak = Rc::downgrade(&ui);
                let rebuild_source_handle = Rc::clone(&rebuild_source);
                let source_id =
                    glib::timeout_add_local_once(Duration::from_millis(16), move || {
                        if let Some(ui) = ui_weak.upgrade() {
                            let mut state = ui.borrow_mut();
                            if state.panel_is_visible() {
                                state.flush_list_rebuild();
                            }
                        }
                        *rebuild_source_handle.borrow_mut() = None;
                    });
                *rebuild_source.borrow_mut() = Some(source_id);
            }
        }
    });
}

#[cfg(test)]
#[path = "tests/app.rs"]
mod tests;
