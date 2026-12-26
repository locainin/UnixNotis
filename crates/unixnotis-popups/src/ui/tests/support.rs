use std::path::Path;

use crate::ui::UiState;
use gtk::prelude::*;
use unixnotis_core::{Config, ThemePaths};
use unixnotis_ui::css::CssManager;

pub(super) fn theme_paths(root: &Path) -> ThemePaths {
    let root = root.to_path_buf();
    ThemePaths {
        base_dir: root.clone(),
        base_css: root.join("base.css"),
        popup_css: root.join("popup.css"),
        panel_css: root.join("panel.css"),
        widgets_css: root.join("widgets.css"),
        media_css: root.join("media.css"),
    }
}

pub(super) fn popup_state(
    application_id: &str,
    config: Config,
) -> (UiState, tokio::sync::mpsc::Receiver<crate::dbus::UiCommand>) {
    let app = gtk::Application::builder()
        .application_id(application_id)
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk::gio::Cancellable>)
        .expect("register popup test application");
    let root = std::env::temp_dir().join(application_id);
    let (command_tx, command_rx) = tokio::sync::mpsc::channel(4);
    let css = CssManager::new_popup(theme_paths(&root), config.theme.clone());
    let mut state = UiState::new(&app, config, root.join("config.toml"), css);
    state.command_tx = command_tx;
    (state, command_rx)
}

pub(super) fn popup_root(state: &UiState, id: u32) -> gtk::Box {
    state.popups[&id]
        .widgets
        .as_ref()
        .expect("visible popup")
        .root
        .clone()
}
