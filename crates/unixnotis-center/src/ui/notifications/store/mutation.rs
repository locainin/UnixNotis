//! Notification list update and close mutation logic
//!
//! These paths own entry-level changes after the list has already been constructed

use tracing::debug;
use unixnotis_core::{
    should_archive_closed_notification, CloseReason, NotificationKey, NotificationView,
};

use super::types::NotificationList;

impl NotificationList {
    pub fn add_or_update_active(&mut self, notification: NotificationView) {
        let id = notification.id;
        let existing_entry = self.entries.get(&id);
        if existing_entry.is_some_and(|entry| entry.view.generation > notification.generation) {
            // Reordered signals must never roll a row back to an older payload
            debug!(
                id,
                generation = notification.generation,
                "stale row update skipped"
            );
            return;
        }
        let key = if let Some(entry) = existing_entry {
            let old_key = entry.app_key.clone();
            let was_active = entry.is_active;
            let same_group = entry.view.attribution.group_key == notification.attribution.group_key;
            let key = if same_group {
                old_key.clone()
            } else {
                self.intern_key(&notification.attribution.group_key)
            };
            let was_front = was_active && self.active_order.front() == Some(&id);
            let entry = self.entries.get_mut(&id).expect("existing notification");
            entry.view = std::rc::Rc::new(notification);
            entry.is_active = true;
            entry.app_key = key.clone();

            // A replacement at the head of an unfiltered list may reuse its GTK objects
            if was_front
                && key == old_key
                && !self.filter_active()
                && !self.needs_rebuild
                && self.group_span_matches_visible_shape(&key)
            {
                self.refresh_front_row(id, &key);
                return;
            }

            if was_active {
                self.active_order.retain(|entry| *entry != id);
            } else {
                self.history_order.retain(|entry| *entry != id);
            }
            self.index_remove(&old_key, id);
            if key != old_key {
                self.dirty_groups.insert(old_key);
            }
            key
        } else {
            self.insert_entry(notification, true)
        };
        self.active_order.push_front(id);
        self.grouped_cache
            .entry(key.clone())
            .or_default()
            .insert(0, id);
        self.dirty_groups.insert(key);
        debug!(id, active = true, "notification upserted");
        self.trim_to_limits();
        self.request_rebuild();
    }

    pub fn mark_closed(&mut self, key: NotificationKey, reason: CloseReason) {
        let id = key.id;
        let Some(current) = self.entries.get(&id) else {
            return;
        };
        if current.view.generation != key.generation {
            // A close for an older generation cannot mutate its replacement
            debug!(id, generation = key.generation, "stale row close skipped");
            return;
        }
        let group_key = current.app_key.clone();
        self.dirty_groups.insert(group_key.clone());
        if !should_archive_entry(&current.view, reason, self.transient_to_history) {
            self.remove_entry(id);
            debug!(id, ?reason, "notification removed");
            self.request_rebuild();
            return;
        }

        let entry = self.entries.get_mut(&id).expect("known notification");
        if entry.is_active {
            entry.is_active = false;
            self.active_order.retain(|entry| *entry != id);
        } else {
            self.history_order.retain(|entry| *entry != id);
        }
        self.history_order.push_front(id);
        self.index_archive(&group_key, id);
        debug!(id, ?reason, "notification archived");
        self.trim_to_limits();
        self.request_rebuild();
    }

    pub fn toggle_group(&mut self, key: &str) {
        let key = self.intern_key(key);
        let expanded = self.group_expanded.entry(key.clone()).or_insert(false);
        *expanded = !*expanded;
        self.dirty_groups.insert(key.clone());
        debug!(app = key.as_ref(), expanded = *expanded, "group toggled");
        self.request_rebuild();
    }

    pub fn total_count(&self) -> usize {
        self.active_order.len() + self.history_order.len()
    }

    pub(in crate::ui) fn set_time_slice(&mut self, slice: Option<std::ops::Range<i64>>) {
        self.time_slice = slice;
        self.group_ranges.clear();
        self.request_rebuild();
    }

    pub fn set_filter_query(&mut self, query: &str) -> bool {
        let normalized = Self::normalize_filter_query(query);
        if self.filter_query == normalized {
            return false;
        }
        self.filter_query = normalized;
        // Filter changes affect every group; force a full pass to avoid stale ranges
        self.group_ranges.clear();
        self.request_rebuild();
        true
    }
}

impl NotificationList {
    fn refresh_front_row(&self, id: u32, key: &std::rc::Rc<str>) {
        let entry = &self.entries[&id];
        let count = self.grouped_cache[key].len();
        let expanded = self.group_expanded.get(key).copied().unwrap_or(false);
        entry.item.update(super::item::RowData::notification(
            key.clone(),
            entry.view.clone(),
            is_collapsed_group_preview(expanded, count),
            super::blocks::collapsed_stack_depth(count, expanded),
            expanded,
            true,
            self.row_presentation(entry.received_at_ms),
        ));
        if let Some(header) = self.group_headers.get(key) {
            header.update(super::item::RowData::group_header(
                key.clone(),
                count,
                expanded,
                entry.view.clone(),
            ));
        }
    }

    fn group_span_matches_visible_shape(&self, key: &std::rc::Rc<str>) -> bool {
        let Some(ids) = self.grouped_cache.get(key) else {
            return false;
        };
        let visible_ids = self.visible_ids_for_group(ids);
        let desired_len = self.group_block_len(key, visible_ids.as_ref());
        self.group_ranges
            .get(key)
            .is_some_and(|range| range.len == desired_len)
    }
}

const fn is_collapsed_group_preview(expanded: bool, group_len: usize) -> bool {
    !expanded && group_len > 1
}

const fn should_archive_entry(
    notification: &NotificationView,
    reason: CloseReason,
    transient_to_history: bool,
) -> bool {
    // The center should follow the daemon archive rule instead of guessing locally
    should_archive_closed_notification(reason, notification.is_transient, transient_to_history)
}

#[cfg(test)]
#[path = "tests/mutation.rs"]
mod tests;
