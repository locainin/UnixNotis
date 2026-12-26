//! Statistic cards and their shared refresh schedule

use std::time::{Duration, Instant};
use unixnotis_core::{css::hooks, IconAssetResolver, WidgetsConfig};

use super::super::grid::build_grid;
use super::{refresh::refresh_items, StatItem};

pub struct StatGrid {
    root: gtk::FlowBox,
    items: Vec<StatItem>,
}

impl StatGrid {
    pub fn new(widgets: &WidgetsConfig, icon_resolver: &IconAssetResolver) -> Option<Self> {
        let items: Vec<_> = widgets
            .stats
            .iter()
            .filter(|config| config.enabled)
            .map(|config| StatItem::new(config.clone(), icon_resolver))
            .collect();
        let root = build_grid(
            hooks::stat_card::GRID,
            widgets.stat_columns,
            widgets.grid_spacing,
            items.iter().map(StatItem::root),
        )?;
        Some(Self { root, items })
    }

    pub const fn root(&self) -> &gtk::FlowBox {
        &self.root
    }

    pub fn refresh(&self, base_interval: Duration, force: bool) {
        refresh_items(&self.items, base_interval, force);
    }

    pub fn next_refresh_in(&self, now: Instant) -> Option<Duration> {
        self.items
            .iter()
            .filter_map(|item| item.next_refresh_in(now))
            .min()
    }
}

#[cfg(test)]
#[path = "tests/grid.rs"]
mod tests;
