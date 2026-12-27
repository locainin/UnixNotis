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
        let old_group = existing_entry.map(|entry| entry.app_key.clone());
        let was_in_active = existing_entry.is_some_and(|entry| entry.is_active);
        let was_in_history = existing_entry.is_some() && !was_in_active;
        // Snapshot ordering state before any mutations; used to decide whether a full rebuild
        // is necessary because rebuilds are expensive for large histories
        let was_front = self.active_order.front().copied() == Some(id);
        let needs_new_key = existing_entry.is_some_and(|entry| {
            entry.view.attribution.group_key != notification.attribution.group_key
        });
        let new_key = if needs_new_key {
            Some(self.intern_key(&notification.attribution.group_key))
        } else {
            None
        };

        // Track whether this update changes grouping or ordering. If not, update in place
        let mut existing = false;
        let mut group_changed = false;
        if let Some(entry) = self.entries.get_mut(&id) {
            existing = true;
            if let Some(key) = new_key {
                entry.app_key = key;
                group_changed = true;
            }
            entry.view = std::rc::Rc::new(notification);
            entry.is_active = true;
        } else {
            self.insert_entry(notification, true);
        }

        let mut ordering_changed = false;
        if existing {
            // Reorder only when the notification is not already at the front
            if should_move_active_to_front(was_in_history, was_in_active, was_front) {
                self.history_order.retain(|entry| *entry != id);
                self.active_order.retain(|entry| *entry != id);
                self.active_order.push_front(id);
                ordering_changed = true;
            }
        }

        // Fast path: when the group and ordering are unchanged, update the row and header only
        if existing
            && !group_changed
            && was_in_active
            && !ordering_changed
            && !self.filter_active()
            && !self.needs_rebuild
        {
            if let Some(entry) = self.entries.get(&id) {
                if !self.group_span_matches_visible_shape(&entry.app_key) {
                    // Span changes still need the rebuild path
                    // Header count and collapsed preview state must move as one visible update
                    self.dirty_groups.insert(entry.app_key.clone());
                    self.request_rebuild();
                    debug!(id, active = true, "notification group shape changed");
                    return;
                }

                // Compute preview state from cached grouping instead of rebuilding the store
                let expanded = self
                    .group_expanded
                    .get(&entry.app_key)
                    .copied()
                    .unwrap_or(false);
                let group_len = self.grouped_cache.get(&entry.app_key).map_or(0, Vec::len);
                let collapsed_group_preview = is_collapsed_group_preview(expanded, group_len);
                let stack_depth = super::blocks::collapsed_stack_depth(group_len, expanded);
                let presentation = super::item::RowPresentation {
                    received_at_ms: entry.received_at_ms,
                    show_metadata: self.show_notification_metadata,
                    show_thumbnail: self.show_notification_thumbnails,
                    show_avatar: self.show_notification_avatars,
                    reduced_motion: self.reduced_motion,
                    metadata: self.notification_metadata.clone(),
                    card_corners: self.notification_corners,
                    decoration: self.notification_decoration,
                    layout: self.notification_layout,
                };
                // Update the row object in-place when the visible span stays identical
                let row = super::item::RowData::notification(
                    entry.app_key.clone(),
                    entry.view.clone(),
                    collapsed_group_preview,
                    stack_depth,
                    expanded,
                    entry.is_active,
                    presentation,
                );
                entry.item.update(row);
                if let Some(ids) = self.grouped_cache.get(&entry.app_key) {
                    if ids.first().copied() == Some(id) {
                        let expanded = self
                            .group_expanded
                            .get(&entry.app_key)
                            .copied()
                            .unwrap_or(false);
                        if let Some(header) = self.group_headers.get(&entry.app_key) {
                            // Refresh the group header count and sample notification
                            header.update(super::item::RowData::group_header(
                                entry.app_key.clone(),
                                ids.len(),
                                expanded,
                                entry.view.clone(),
                            ));
                        }
                    }
                }
            }
            debug!(id, active = true, "notification updated in place");
            return;
        }

        if existing {
            if let Some(entry) = self.entries.get(&id) {
                let current_key = entry.app_key.clone();
                if let Some(old_key) = old_group.as_ref() {
                    if old_key.as_ref() != current_key.as_ref() {
                        // App-name changes can move the notification between groups
                        // Rebuild only the two affected group indices
                        self.rebuild_group_index_for_key(old_key);
                        self.rebuild_group_index_for_key(&current_key);
                    } else if !was_in_active {
                        // A history row can re-enter the live lane on a new signal
                        self.index_remove(&current_key, id, false);
                        self.index_insert_front(&current_key, id, true);
                    } else if ordering_changed {
                        self.index_move_to_front(&current_key, id, true);
                    }
                }
            }
        }

        let current_key = self.entries.get(&id).map(|entry| entry.app_key.clone());
        if let Some(key) = current_key {
            self.dirty_groups.insert(key);
        }
        if group_changed {
            if let Some(old_key) = old_group {
                self.dirty_groups.insert(old_key);
            }
        }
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
        let group_key = self.entries.get(&id).map(|entry| entry.app_key.clone());
        let should_archive = self.entries.get(&id).is_some_and(|entry| {
            should_archive_entry(entry.view.as_ref(), reason, self.transient_to_history)
        });

        if !should_archive {
            // Rows that do not belong in history should disappear fully from the list
            self.remove_entry(id);
            if let Some(key) = group_key {
                self.dirty_groups.insert(key);
            }
            debug!(id, ?reason, "notification removed");
            self.request_rebuild();
            return;
        }

        if let Some(entry) = self.entries.get_mut(&id) {
            entry.is_active = false;
        }
        self.active_order.retain(|entry| *entry != id);
        self.history_order.retain(|entry| *entry != id);
        // Closed notifications are moved to history front to preserve recency ordering
        self.history_order.push_front(id);
        if let Some(key) = group_key {
            self.index_remove(&key, id, true);
            self.index_insert_front(&key, id, false);
            self.dirty_groups.insert(key);
        }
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
        let normalized = self.normalize_filter_query(query);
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

const fn should_move_active_to_front(
    was_in_history: bool,
    was_in_active: bool,
    was_front: bool,
) -> bool {
    was_in_history || !was_in_active || !was_front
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
