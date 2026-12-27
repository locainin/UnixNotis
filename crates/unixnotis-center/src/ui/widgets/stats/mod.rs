//! Statistic cards and grid orchestration

mod builtin;
mod card;
mod grid;
mod model;
mod refresh;
mod render;
mod style;

pub use grid::StatGrid;
use model::StatItem;
pub(in crate::ui) use style::clear_battery_state;
