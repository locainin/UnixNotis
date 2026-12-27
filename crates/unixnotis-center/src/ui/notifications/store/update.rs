//! Notification list rebuild and incremental update logic
//!
//! Keeps list-store mutation logic separate from data mutation methods

use std::rc::Rc;

use gio::prelude::ListModelExt;
use gtk::prelude::WidgetExt;
use tracing::debug;

use super::blocks;
use super::types::{GroupRange, NotificationList};
use crate::ui::notifications::row::empty::update_empty_row;

impl NotificationList {
    pub fn flush_rebuild(&mut self) {
        if !self.needs_rebuild {
            return;
        }
        self.needs_rebuild = false;
        let mut group_order = std::mem::take(&mut self.group_order);
        self.collect_group_order(&mut group_order);

        // Only mutations can remove groups between snapshots. An empty disconnect
        // flush has no dirty groups and must preserve expansion until the next seed
        for key in &self.dirty_groups {
            if !self.grouped_cache.contains_key(key) {
                self.group_headers.remove(key);
                self.group_expanded.remove(key);
            }
        }

        if should_rebuild_from_scratch(self.store.n_items(), self.group_ranges.len()) {
            self.rebuild_list(&group_order);
        } else {
            self.apply_updates(&group_order);
        }
        self.group_order = group_order;
        self.dirty_groups.clear();
        self.interned.retain(intern_key_is_live);
        self.update_empty_overlay();
    }

    pub const fn needs_rebuild(&self) -> bool {
        self.needs_rebuild
    }

    fn rebuild_list(&mut self, group_order: &[Rc<str>]) {
        let mut items = std::mem::take(&mut self.items_scratch);
        items.clear();
        let mut keys = std::mem::take(&mut self.keys_scratch);
        keys.clear();
        self.group_ranges.clear();
        for key in group_order {
            let start = items.len();
            let len = self.append_group_block(key, &mut items, &mut keys);
            self.group_ranges
                .insert(key.clone(), GroupRange { start, len });
        }

        let mut current_keys = std::mem::take(&mut self.current_keys);
        let store_len = self.store.n_items() as usize;
        let keys_match_store = store_len == current_keys.len();
        // If the GTK store length drifted, cached keys can no longer define a safe splice window
        // Replace the visible store from scratch while keeping the logical keys authoritative
        let (prefix, suffix) = if keys_match_store {
            blocks::common_prefix_suffix(&current_keys, &keys)
        } else {
            (0, 0)
        };
        // Common edges are disjoint and bounded by both lengths
        let current_mid = store_len - prefix - suffix;
        let next_mid = &items[prefix..items.len() - suffix];
        if current_mid != 0 || !next_mid.is_empty() {
            self.store
                .splice(prefix as u32, current_mid as u32, next_mid);
        }

        current_keys.clear();
        self.current_keys = keys;
        self.keys_scratch = current_keys;
        items.clear();
        self.items_scratch = items;

        debug!(
            groups = group_order.len(),
            active = self.active_order.len(),
            history = self.history_order.len(),
            "rebuilt notification list"
        );
    }

    fn apply_updates(&mut self, group_order: &[Rc<str>]) {
        // Old positions are only needed for removals. Recompute final positions
        // once in display order instead of shifting every range after each splice
        let mut kept = std::mem::take(&mut self.group_ranges);
        let mut remove_ranges = Vec::new();
        kept.retain(|key, range| {
            let keep = !self.dirty_groups.contains(key)
                && self.grouped_cache.get(key).is_some_and(|ids| {
                    let visible = self.visible_ids_for_group(ids);
                    !visible.is_empty() && self.group_block_len(key, &visible) == range.len
                });
            if !keep {
                remove_ranges.push(*range);
            }
            keep
        });
        for range in merge_adjacent_ranges(remove_ranges).into_iter().rev() {
            self.remove_block(range.start, range.len);
        }

        let mut cursor = 0;
        let mut pending_items = std::mem::take(&mut self.items_scratch);
        let mut pending_keys = std::mem::take(&mut self.keys_scratch);
        self.group_ranges = kept;
        for key in group_order {
            if let Some(range) = self.group_ranges.get_mut(key) {
                // Insert the contiguous batch before the next unchanged group
                range.start = cursor + pending_items.len();
                let len = range.len;
                cursor += self.insert_block(cursor, &pending_items, &pending_keys);
                pending_items.clear();
                pending_keys.clear();
                cursor += len;
            } else {
                let start = cursor + pending_items.len();
                let len = self.append_group_block(key, &mut pending_items, &mut pending_keys);
                self.group_ranges
                    .insert(key.clone(), GroupRange { start, len });
            }
        }
        self.insert_block(cursor, &pending_items, &pending_keys);
        pending_items.clear();
        pending_keys.clear();
        self.items_scratch = pending_items;
        self.keys_scratch = pending_keys;

        // Each range carries the desired span from the model, independent of GTK
        let expected_len: usize = self.group_ranges.values().map(|range| range.len).sum();
        let actual_len = self.store.n_items() as usize;
        if actual_len != expected_len || self.group_ranges.len() != group_order.len() {
            debug!(expected_len, actual_len, "list shape mismatch; rebuilding");
            self.rebuild_list(group_order);
        }
    }

    pub(in crate::ui::notifications) const fn request_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    pub(in crate::ui::notifications) fn update_empty_overlay(&self) {
        let is_empty = self.store.n_items() == 0;
        let counts = self.notification_counts();
        let text = if counts.filter_active && counts.total > 0 && counts.matching == 0 {
            &self.no_matching_text
        } else {
            &self.empty_text
        };
        // Search with existing notifications needs different feedback from a truly empty list
        update_empty_row(&self.empty_overlay, text);
        // Compare against the widget's own visible flag
        // Effective visibility can flip with parent state and leave the overlay logically stale
        if self.empty_overlay.get_visible() != is_empty {
            self.empty_overlay.set_visible(is_empty);
        }
    }
}

const fn should_rebuild_from_scratch(store_items: u32, group_range_count: usize) -> bool {
    store_items == 0 || group_range_count == 0
}

fn intern_key_is_live(key: &Rc<str>) -> bool {
    Rc::strong_count(key) > 1
}

fn merge_adjacent_ranges(mut ranges: Vec<GroupRange>) -> Vec<GroupRange> {
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<GroupRange> = Vec::new();
    for range in ranges {
        if let Some(last) = merged.last_mut() {
            if last.start + last.len == range.start {
                // Adjacent removals are merged to reduce ListStore splice calls
                last.len += range.len;
                continue;
            }
        }
        merged.push(range);
    }
    merged
}

#[cfg(test)]
#[path = "tests/update.rs"]
mod tests;
