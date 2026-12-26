//! Notification list block assembly and list-store mutation helpers

use std::collections::hash_map::Entry;
use std::rc::Rc;

use gio::prelude::{Cast, ListModelExt};

use super::item::RowData;
use super::types::{NotificationEntry, NotificationList};
use super::RowItem;

impl NotificationList {
    pub(super) fn group_is_expanded(&self, key: &Rc<str>) -> bool {
        self.group_expanded.get(key).copied().unwrap_or(
            self.notification_layout.grouping == unixnotis_core::NotificationGrouping::Expanded,
        )
    }

    pub(super) fn refresh_card(&self, entry: &NotificationEntry, count: usize, expanded: bool) {
        entry.item.update(RowData::notification(
            entry.app_key.clone(),
            entry.view.clone(),
            !expanded && count > 1,
            collapsed_stack_depth(count, expanded),
            expanded,
            entry.is_active,
            self.row_presentation(entry.received_at_ms),
        ));
    }

    pub(super) fn append_flat_rows(&self, items: &mut Vec<RowItem>) {
        // A single pass preserves interleaved applications and keeps history below live rows
        for id in self.active_order.iter().chain(&self.history_order) {
            let entry = &self.entries[id];
            if self.entry_matches_filter(&entry.view) {
                self.refresh_card(entry, 1, false);
                items.push(entry.item.clone());
            }
        }
    }

    pub(super) fn append_group_block(&mut self, key: &Rc<str>, items: &mut Vec<RowItem>) -> usize {
        // The display order only contains groups with visible entries. Borrow
        // unfiltered IDs directly and append rows into the shared splice buffers
        let ids = self.visible_ids_for_group(&self.grouped_cache[key]);
        let Some(first_entry) = ids.first().and_then(|id| self.entries.get(id)) else {
            return 0;
        };
        let expanded = self.group_is_expanded(key);
        let len = block_len(expanded, ids.len());
        items.reserve(len);
        let data = RowData::group_header(
            key.clone(),
            ids.len(),
            expanded,
            first_entry.view.clone(),
            self.row_presentation(0),
        );
        let header = match self.group_headers.entry(key.clone()) {
            Entry::Occupied(entry) => {
                entry.get().update(data);
                entry.into_mut()
            }
            Entry::Vacant(entry) => entry.insert(RowItem::new(data)),
        };
        items.push(header.clone());

        // Collapsed groups render the newest content row under their shared header
        for id in ids.iter().take(len - 1) {
            let entry = &self.entries[id];
            self.refresh_card(entry, ids.len(), expanded);
            items.push(entry.item.clone());
        }

        len
    }

    pub(in crate::ui::notifications) fn group_block_len(
        &self,
        key: &Rc<str>,
        ids: &[u32],
    ) -> usize {
        let expanded = self.group_is_expanded(key);
        block_len(expanded, ids.len())
    }

    pub(super) fn insert_block(&self, start: usize, items: &[RowItem]) -> usize {
        if !items.is_empty() {
            self.store.splice(start as u32, 0, items);
        }
        items.len()
    }
}

// A nonempty group has one header plus either all rows or the newest preview
const fn block_len(expanded: bool, count: usize) -> usize {
    if count == 0 {
        0
    } else if expanded {
        1 + count
    } else {
        2
    }
}

pub(in crate::ui::notifications) fn collapsed_stack_depth(count: usize, expanded: bool) -> u8 {
    if expanded {
        return 0;
    }
    // One hidden item adds one layer and larger groups cap at two quiet silhouettes
    count.saturating_sub(1).min(2) as u8
}

pub(super) fn common_prefix_suffix(store: &gio::ListStore, next: &[RowItem]) -> (usize, usize) {
    // Reusing an ID does not mean a recycled card is still bound to the same GTK object
    let len = store.n_items() as usize;
    let shared = len.min(next.len());
    let matches =
        |index: usize, row: &RowItem| store.item(index as u32).as_ref() == Some(row.upcast_ref());
    let prefix = (0..shared).take_while(|&i| matches(i, &next[i])).count();
    let suffix = (0..shared - prefix)
        .take_while(|&i| matches(len - i - 1, &next[next.len() - i - 1]))
        .count();
    (prefix, suffix)
}

#[cfg(test)]
#[path = "tests/blocks.rs"]
mod tests;
