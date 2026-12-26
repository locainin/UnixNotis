//! Panel geometry module wiring

mod layout;
pub(super) mod monitor;

pub(super) use layout::{apply_anchor, map_keyboard_mode, resolve_panel_size};
pub(in crate::ui) use layout::{
    apply_panel_config, configure_window, refit_content, requested_panel_width, size_content,
};
