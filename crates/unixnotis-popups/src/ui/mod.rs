//! Popup UI state, layout, and event handling

mod config_reload;
pub mod css_reload;
mod entry;
mod icons;
mod popups;
mod state;
mod window;

pub use state::UiState;

#[cfg(test)]
#[path = "tests/support.rs"]
mod support;
