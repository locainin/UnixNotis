//! Statistic grid refresh waves

use std::time::Duration;

use super::super::refresh::refresh_items;
use super::StatGrid;

impl StatGrid {
    pub fn refresh(&self, base_interval: Duration, force: bool) {
        refresh_items(&self.items, base_interval, force);
    }
}
