//! Built-in statistic sources and refresh infrastructure

mod battery;
mod cpu;
mod detect;
mod dispatch;
pub(in crate::ui::widgets::stats) mod group;
mod load;
mod memory;
mod model;
mod network;
#[cfg(test)]
mod tests;
pub(in crate::ui::widgets::stats) mod worker;

pub(super) use model::{BuiltinStat, BuiltinStatKey};
