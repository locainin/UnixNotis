//! Dispatch each due card once and share built-in readings across matching cards

use std::collections::HashMap;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use unixnotis_core::PanelDebugLevel;

use super::super::builtin::BuiltinStatKey;
use super::super::StatItem;
use super::builtin::RefreshGroup;
use crate::diagnostics::panel_debug as debug;
use crate::ui::widgets::command_runtime::backoff::INFLIGHT_REFRESH_RECHECK;

pub(super) fn dispatch_refreshes(
    items: &[StatItem],
    now: Instant,
    base_interval: Duration,
    force: bool,
) -> HashMap<BuiltinStatKey, RefreshGroup> {
    let mut groups = HashMap::new();
    for item in items {
        // A forced refresh can bypass backoff but must never overlap a pending sample
        if !item.root.is_visible()
            || item.inflight.get()
            || !item.refresh_backoff.borrow().should_refresh(now, force)
        {
            continue;
        }
        debug::log(PanelDebugLevel::Verbose, || {
            format!("stat refresh: {}", item.config.label)
        });

        if let Some(plugin) = &item.config.plugin {
            item.refresh_plugin(plugin, base_interval);
        } else if let Some(stat) = item.builtin.borrow_mut().take() {
            // Returning a sample restores the reader and releases each card's in-flight flag
            item.inflight.set(true);
            groups
                .entry(stat.key())
                .or_insert_with(|| RefreshGroup {
                    stat,
                    items: Vec::new(),
                })
                .items
                .push(item.clone());
        } else if let Some(command) = &item.config.cmd {
            item.refresh_command(command, base_interval);
        } else {
            item.refresh_missing(base_interval);
        }
    }
    groups
}

impl StatItem {
    fn refresh_missing(&self, base_interval: Duration) {
        // Missing sources settle on the placeholder without spinning
        let changed = self.apply_value("n/a");
        self.refresh_backoff
            .borrow_mut()
            .note_success(Instant::now(), base_interval, changed);
    }

    pub(in crate::ui::widgets::stats) fn next_refresh_in(&self, now: Instant) -> Option<Duration> {
        if !self.root.is_visible() {
            return None;
        }
        if self.inflight.get() {
            // Slow sources should not create a tight scheduler loop
            return Some(INFLIGHT_REFRESH_RECHECK);
        }
        self.refresh_backoff
            .borrow()
            .next_due_in(now)
            .or(Some(Duration::ZERO))
    }
}
