//! Statistic card refresh dispatch and scheduling gates

mod builtin;
mod command;
mod dispatch;
mod plugin;

use super::StatItem;
use std::time::{Duration, Instant};

pub(super) fn refresh_items(items: &[StatItem], base_interval: Duration, force: bool) {
    let groups = dispatch::dispatch_refreshes(items, Instant::now(), base_interval, force);
    for group in groups.into_values() {
        group.refresh(base_interval);
    }
}

#[cfg(test)]
mod tests;
