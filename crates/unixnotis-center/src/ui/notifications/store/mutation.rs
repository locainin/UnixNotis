//! Notification list update and close mutation logic
//!
//! These paths own entry-level changes after the list has already been constructed

use tracing::debug;
use unixnotis_core::{
    should_archive_closed_notification, CloseReason, NotificationKey, NotificationView,
};

use super::types::NotificationList;

impl NotificationList {
    // Report actual mutations so replays cannot reset the panel scroll position
    pub fn add_or_update_active(
        &mut self,
        panel_visible: bool,
        notification: NotificationView,
    ) -> bool {
        let id = notification.id;
        let key = if let Some(entry) = self.entries.get(&id) {
            // A seed can already contain a buffered signal, including its archived row
            // Every real replacement gets a fresh generation even when the ID is reused
            if entry.view.generation >= notification.generation {
                debug!(
                    id,
                    generation = notification.generation,
                    "stale row update skipped"
                );
                return false;
            }
            let old_key = entry.app_key.clone();
            let was_active = entry.is_active;
            let same_group = entry.view.attribution.group_key == notification.attribution.group_key;
            let was_front = was_active && self.active_order.front() == Some(&id);
            let key = if same_group {
                old_key.clone()
            } else {
                self.intern_key(&notification.attribution.group_key)
            };
            // The first active item cannot move. Its block stays valid if filter
            // membership is unchanged, even when a search or time slice is active
            let stable_front = was_front && key == old_key;
            let defer = !panel_visible || self.needs_rebuild;
            let was_visible =
                stable_front && !defer && self.entry_matches_filter(&self.entries[&id].view);
            let entry = self.entries.get_mut(&id).expect("existing notification");
            // A valid new receipt time must agree with the activity filter on replacements
            if let Some(received) = super::lifecycle::receipt_time(&notification) {
                entry.received_at_ms = received;
            }
            // Front-row replacements can bypass the full rebuild
            self.critical_count -= usize::from(entry.is_critical());
            entry.view = std::rc::Rc::new(notification);
            self.critical_count += usize::from(entry.is_critical());
            entry.is_active = true;
            entry.app_key = key.clone();

            if stable_front && defer {
                // Keep the latest generation in the model without touching hidden widgets
                // The next list flush reads it once, even after a burst of replacements
                self.dirty_groups.insert(key);
                self.request_rebuild();
                return true;
            }
            if stable_front {
                let visible = self.entry_matches_filter(&self.entries[&id].view);
                if !visible && !was_visible {
                    return true;
                }
                if visible && was_visible {
                    if self.notification_layout.grouping
                        == unixnotis_core::NotificationGrouping::Flat
                    {
                        self.refresh_card(&self.entries[&id], 1, false);
                        return true;
                    }
                    if let Some(count) = self.visible_front_count(&key) {
                        self.refresh_front_row(id, &key, count);
                        return true;
                    }
                }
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
        true
    }

    pub fn mark_closed(&mut self, key: NotificationKey, reason: CloseReason) -> bool {
        let id = key.id;
        let Some(current) = self.entries.get(&id) else {
            return false;
        };
        if current.view.generation != key.generation {
            // A close for an older generation cannot mutate its replacement
            debug!(id, generation = key.generation, "stale row close skipped");
            return false;
        }
        let archive = should_archive_entry(&current.view, reason, self.transient_to_history);
        // Replayed close signals cannot promote old history, explicit dismissal still removes it
        if !current.is_active && archive {
            return false;
        }
        if !archive {
            self.remove_entry(id);
            debug!(id, ?reason, "notification removed");
            self.request_rebuild();
            return true;
        }

        let group_key = current.app_key.clone();
        self.entries
            .get_mut(&id)
            .expect("known notification")
            .is_active = false;
        self.active_order.retain(|entry| *entry != id);
        self.history_order.push_front(id);
        self.index_archive(&group_key, id);
        self.dirty_groups.insert(group_key);
        debug!(id, ?reason, "notification archived");
        self.trim_to_limits();
        self.request_rebuild();
        true
    }

    pub fn toggle_group(&mut self, key: &str) {
        // Delayed clicks can outlive their group or a switch to the flat list
        if self.notification_layout.grouping == unixnotis_core::NotificationGrouping::Flat {
            return;
        }
        let normalized = self.normalize_group_key(key);
        let Some((key, _)) = self.grouped_cache.get_key_value(normalized.as_ref()) else {
            return;
        };
        let expanded = !self.group_is_expanded(key);
        self.group_expanded.insert(key.clone(), expanded);
        self.dirty_groups.insert(key.clone());
        debug!(app = key.as_ref(), expanded, "group toggled");
        self.request_rebuild();
    }

    pub fn total_count(&self) -> usize {
        self.active_order.len() + self.history_order.len()
    }

    pub(in crate::ui) fn set_time_slice(&mut self, slice: Option<std::ops::Range<i64>>) {
        if self.time_slice == slice {
            return;
        }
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
    fn refresh_front_row(&self, id: u32, key: &std::rc::Rc<str>, count: usize) {
        let entry = &self.entries[&id];
        let expanded = self.group_is_expanded(key);
        self.refresh_card(entry, count, expanded);
        if let Some(header) = self.group_headers.get(key) {
            header.update(super::item::RowData::group_header(
                key.clone(),
                count,
                expanded,
                entry.view.clone(),
                self.row_presentation(0),
            ));
        }
    }

    fn visible_front_count(&self, key: &std::rc::Rc<str>) -> Option<usize> {
        let ids = self.grouped_cache.get(key)?;
        let visible = self.visible_ids_for_group(ids);
        let range = self.group_ranges.get(key)?;
        (range.len == self.group_block_len(key, &visible)).then_some(visible.len())
    }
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
