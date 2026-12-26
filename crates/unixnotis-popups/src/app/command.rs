//! Popup application startup and GTK runtime ownership

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use anyhow::Result;
use clap::Parser;
use glib::MainContext;
use gtk::prelude::*;
use tracing::info;
use unixnotis_ui::{css, presentation::register_semantic_badges};

use crate::{dbus, ui};

const UI_EVENT_QUEUE_CAPACITY: usize = 512;

#[derive(Parser, Debug)]
#[command(author, version, about)]
pub struct Args {
    /// Path to config.toml
    #[arg(long)]
    pub(super) config: Option<PathBuf>,
}

pub fn run(args: Args) -> Result<glib::ExitCode> {
    register_semantic_badges().map_err(anyhow::Error::msg)?;
    let (config, config_path, theme_paths) = unixnotis_ui::prepare_ui(args.config.as_deref())?;

    let app = gtk::Application::new(Some("com.unixnotis.Popups"), Default::default());
    // Activation can happen more than once in one process, so runtime setup
    // needs one gate that makes repeated activation a no-op
    let activation_started = Rc::new(Cell::new(false));

    app.connect_activate(move |app| {
        // Repeated activation should not start a second D-Bus runtime or watcher set
        if activation_started.replace(true) {
            info!("popup activation ignored because runtime is already initialized");
            return;
        }

        // Bound the queue so a stalled UI cannot grow memory forever
        let (event_tx, event_rx) = async_channel::bounded(UI_EVENT_QUEUE_CAPACITY);
        let dbus_runtime = dbus::start_dbus_runtime(event_tx.clone());
        let command_tx = dbus_runtime.command_sender();
        let shutdown = dbus_runtime.clone();
        app.connect_shutdown(move |_| {
            shutdown.request_shutdown();
        });

        let mut css_manager = css::CssManager::new_popup(theme_paths.clone(), config.theme.clone());
        css_manager.watch_files(
            &config_path,
            &event_tx,
            dbus::UiEvent::CssReload,
            dbus::UiEvent::ConfigReload,
        );
        let _ = css_manager.apply_to_display();
        let report = css_manager.reload(css::DEFAULT_CSS);
        ui::css_reload::log_reload_failures(&report, "startup");

        let mut ui = ui::UiState::new(
            app,
            config.clone(),
            config_path.clone(),
            command_tx,
            css_manager,
        );
        ui.set_popup_event_sender(event_tx);
        // Composite readiness requires GTK state and a successful D-Bus seed
        dbus_runtime.mark_gtk_ready();
        MainContext::default().spawn_local(async move {
            while let Ok(event) = event_rx.recv().await {
                ui.handle_event(event);
            }
        });
        info!("unixnotis-popups running");
    });

    // Clap already consumed --config, so GTK only needs the program name
    Ok(app.run_with_args(&[env!("CARGO_BIN_NAME")]))
}

#[cfg(test)]
#[path = "tests/command.rs"]
mod tests;
