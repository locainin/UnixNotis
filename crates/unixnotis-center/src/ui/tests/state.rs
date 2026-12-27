use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use gtk::prelude::*;
use tempfile::TempDir;
use unixnotis_core::Config;
use unixnotis_ui::css::CssManager;

use crate::control::{UiCommand, UiEvent};
use crate::media::MediaHandle;
use crate::ui::{UiState, UiStateInit};

static APP_ID: AtomicUsize = AtomicUsize::new(0);

pub(in crate::ui) fn state() -> (TempDir, UiState) {
    build_state(false)
}

pub(in crate::ui) fn media_state() -> (TempDir, UiState) {
    build_state(true)
}

fn build_state(with_media: bool) -> (TempDir, UiState) {
    crate::test_support::configure_command_test_root();
    let serial = APP_ID.fetch_add(1, Ordering::Relaxed);
    let app = gtk::Application::builder()
        .application_id(format!("dev.unixnotis.config.reload.test{serial}"))
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk::gio::Cancellable>)
        .expect("test application should register");

    let mut config = Config::default();
    // External widget processes are irrelevant to configuration application tests
    config.media.enabled = with_media;
    config.widgets.volume.enabled = false;
    config.widgets.brightness.enabled = false;
    config.widgets.toggles.clear();
    config.widgets.stats.clear();
    config.widgets.cards.clear();

    // Keep the directory alive through all reloads and remove it on failure as well
    let config_dir = tempfile::tempdir().expect("test config directory");
    let config_path = config_dir.path().join("config.toml");
    let theme_paths = config.resolve_theme_paths_from(config_dir.path());
    let css = CssManager::new_panel(theme_paths, config.theme.clone());
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel::<UiCommand>(8);
    let (event_tx, _event_rx) = async_channel::bounded::<UiEvent>(8);
    let runtime = Arc::new(tokio::runtime::Runtime::new().expect("test runtime should build"));

    let media_handle = with_media.then(|| {
        let (media_tx, _media_rx) = tokio::sync::mpsc::channel(8);
        MediaHandle::connected(media_tx, runtime.handle().clone())
    });
    let state = UiState::new(UiStateInit {
        app,
        config,
        config_path,
        command_tx,
        css,
        event_tx,
        media_handle,
        runtime,
    });
    (config_dir, state)
}
