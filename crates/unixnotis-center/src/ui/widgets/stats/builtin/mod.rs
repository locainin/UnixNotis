//! Built-in statistic sources and refresh infrastructure

mod battery;
mod cpu;
mod detect;
mod dispatch;
mod load;
mod memory;
mod model;
mod network;
pub(in crate::ui::widgets::stats) mod worker;

pub(super) use battery::BatteryState;
pub(super) use model::{BuiltinStat, BuiltinStatKey};
