use std::fs;
use std::path::Path;

use crate::ui::UiState;
use gtk::prelude::*;
use unixnotis_core::Config;

pub(super) use crate::ui::test_state::state;

pub(super) fn same_widget<W: IsA<gtk::Widget>>(left: &gtk::Widget, right: &W) -> bool {
    left == right.as_ref()
}

pub(super) fn write_config(path: &Path, config: &Config) {
    let text = toml::to_string(config).expect("test config should serialize");
    fs::write(path, text).expect("test config should be written");
}

pub(super) fn enable_missing_panel_layer_fixture(state: &mut UiState) {
    state
        .css
        .update_theme(state.css.theme_paths().clone(), state.config.theme.clone());
    // A popup-only custom layer makes the panel fallback path observable
    fs::write(&state.css.theme_paths().popup_css, "/* popup only */")
        .expect("popup theme fixture should be written");
}
