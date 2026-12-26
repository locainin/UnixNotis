//! Notification list seeding, insertion, and limit trimming
//!
//! These helpers own the base storage lifecycle so mutation code can stay focused on updates

use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use tracing::debug;
use unixnotis_core::{NotificationView, MAX_ACTIVE_NOTIFICATIONS};

use super::item::{RowData, RowItem, RowPresentation};
use super::types::{NotificationEntry, NotificationList};

impl NotificationList {
    pub fn clear_for_disconnect(&mut self) {
        // The daemon may reconnect after the empty list has already been rendered
        self.reset_rows();
        self.request_rebuild();
    }

    pub fn apply_limits(&mut self, max_entries: usize) {
        let changed = self.max_entries != max_entries;
        self.max_entries = max_entries;
        if changed {
            // Trim and rebuild when limits change so list size is immediately correct
            self.trim_to_limits();
            self.request_rebuild();
        }
    }

    fn reset_rows(&mut self) {
        // Reset caches before rebuilding to avoid stale list store content
        self.entries.clear();
        self.critical_count = 0;
        self.active_order.clear();
        self.history_order.clear();
        self.group_headers.clear();
        self.group_order.clear();
        self.grouped_cache.clear();
        self.group_ranges.clear();
        self.interned.clear();
        self.store.remove_all();
        self.dirty_groups.clear();
    }

    pub fn seed(&mut self, active: Vec<NotificationView>, history: Vec<NotificationView>) {
        self.reset_rows();
        // Snapshot lanes are already newest first. Append once per ID, giving the live
        // snapshot priority when a close was observed between the two daemon queries
        for (rows, is_active, limit) in [
            (active, true, MAX_ACTIVE_NOTIFICATIONS),
            (history, false, self.max_entries),
        ] {
            for notification in rows {
                let order = if is_active {
                    &self.active_order
                } else {
                    &self.history_order
                };
                if order.len() >= limit {
                    break;
                }
                let id = notification.id;
                if self.entries.contains_key(&id) {
                    continue;
                }
                let key = self.insert_entry(notification, is_active);
                if is_active {
                    self.active_order.push_back(id);
                } else {
                    self.history_order.push_back(id);
                }
                self.grouped_cache.entry(key).or_default().push(id);
            }
        }
        // Preserve the user's open groups when the daemon sends a new seed
        self.group_expanded
            .retain(|key, _| self.grouped_cache.contains_key(key));

        debug!(
            active = self.active_order.len(),
            history = self.history_order.len(),
            "seeded notification list"
        );
        self.request_rebuild();
    }

    pub(in crate::ui::notifications) fn trim_to_limits(&mut self) {
        // Active order is newest-first, so trimming from the back drops oldest rows
        for id in drain_order_over_limit(&mut self.active_order, MAX_ACTIVE_NOTIFICATIONS) {
            self.drop_entry(id);
        }

        // History uses the same newest-first order and capacity rule as active rows
        for id in drain_order_over_limit(&mut self.history_order, self.max_entries) {
            self.drop_entry(id);
        }
    }

    pub(in crate::ui::notifications) fn insert_entry(
        &mut self,
        notification: NotificationView,
        is_active: bool,
    ) -> Rc<str> {
        let id = notification.id;
        let app_key = self.intern_key(&notification.attribution.group_key);
        let received_at_ms = receipt_time(&notification).unwrap_or_else(now_millis);
        let view = Rc::new(notification);
        let presentation = self.row_presentation(received_at_ms);
        let item = RowItem::new(RowData::notification(
            app_key.clone(),
            view.clone(),
            false,
            0,
            false,
            is_active,
            presentation,
        ));
        let entry = NotificationEntry {
            view,
            is_active,
            received_at_ms,
            app_key: app_key.clone(),
            item,
        };
        self.critical_count += usize::from(entry.is_critical());
        self.entries.insert(id, entry);
        app_key
    }

    pub(super) fn row_presentation(&self, received_at_ms: i64) -> RowPresentation {
        RowPresentation {
            received_at_ms,
            show_metadata: self.show_notification_metadata,
            show_thumbnail: self.show_notification_thumbnails,
            show_avatar: self.show_notification_avatars,
            reduced_motion: self.reduced_motion,
            metadata: self.notification_metadata.clone(),
            card_corners: self.notification_corners,
            decoration: self.notification_decoration,
            layout: self.notification_layout,
        }
    }

    // Trimming and explicit dismissal share the same index and urgency bookkeeping
    fn drop_entry(&mut self, id: u32) {
        if let Some(entry) = self.entries.remove(&id) {
            self.critical_count -= usize::from(entry.is_critical());
            self.index_remove(&entry.app_key, id);
            self.dirty_groups.insert(entry.app_key);
        }
    }

    pub(in crate::ui::notifications) fn remove_entry(&mut self, id: u32) {
        self.drop_entry(id);
        self.active_order.retain(|entry| *entry != id);
        self.history_order.retain(|entry| *entry != id);
    }
}

pub(super) fn receipt_time(notification: &NotificationView) -> Option<i64> {
    notification
        .received_at_unix_seconds
        .checked_mul(1_000)
        .filter(|timestamp| *timestamp > 0)
}

fn now_millis() -> i64 {
    // Local receipt time is a fallback for missing or malformed timestamp values
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
        .unwrap_or(0)
}

fn drain_order_over_limit(order: &mut VecDeque<u32>, max_entries: usize) -> Vec<u32> {
    if max_entries == 0 {
        // A zero limit means the section is disabled, so every id must leave storage
        return order.drain(..).collect();
    }
    if order.len() <= max_entries {
        return Vec::new();
    }

    let remove_count = order.len() - max_entries;
    let mut drained = Vec::with_capacity(remove_count);
    for _ in 0..remove_count {
        // Orders store newest at the front, so the back is always the oldest id
        if let Some(id) = order.pop_back() {
            drained.push(id);
        }
    }
    drained
}

#[cfg(test)]
#[path = "tests/lifecycle.rs"]
mod tests;
