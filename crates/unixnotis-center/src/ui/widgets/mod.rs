//! Widget module wiring and shared exports for the center panel

pub mod cards;
mod command_runtime;
mod command_slider;
mod grid;
mod icon_image;
mod kind_css;
// Plugin schema and JSON parsing helpers for widget-backed commands
mod plugin;
mod refresh;
pub mod stats;
pub mod toggles;

pub use command_runtime::set_command_config_dir;
pub use command_slider::CommandSlider;
pub(super) use grid::apply_grid_layout;
