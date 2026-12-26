//! Notification list block assembly and list-store mutation helpers

use std::collections::hash_map::Entry;
use std::rc::Rc;

use super::item::RowData;
use super::types::{NotificationList, RowKey};
use super::RowItem;

impl NotificationList {
    pub(super) fn append_group_block(
        &mut self,
        key: &Rc<str>,
        items: &mut Vec<RowItem>,
        keys: &mut Vec<RowKey>,
    ) -> usize {
        // The display order only contains groups with visible entries. Borrow
        // unfiltered IDs directly and append rows into the shared splice buffers
        let ids = self.visible_ids_for_group(&self.grouped_cache[key]);
        let Some(first_entry) = ids.first().and_then(|id| self.entries.get(id)) else {
            return 0;
        };
        let expanded = self.group_expanded.get(key).copied().unwrap_or(false);
        let len = block_len(expanded, ids.len());
        items.reserve(len);
        keys.reserve(len);
        let data =
            RowData::group_header(key.clone(), ids.len(), expanded, first_entry.view.clone());
        let header = match self.group_headers.entry(key.clone()) {
            Entry::Occupied(entry) => {
                entry.get().update(data);
                entry.into_mut()
            }
            Entry::Vacant(entry) => entry.insert(RowItem::new(data)),
        };
        items.push(header.clone());
        keys.push(RowKey::GroupHeader { group: key.clone() });

        // Collapsed groups render the newest content row under their shared header
        let collapsed_group_preview = !expanded && ids.len() > 1;
        let stack_depth = collapsed_stack_depth(ids.len(), expanded);
        for id in ids.iter().take(len - 1) {
            let Some(entry) = self.entries.get(id) else {
                continue;
            };
            let presentation = self.row_presentation(entry.received_at_ms);
            let row = RowData::notification(
                entry.app_key.clone(),
                entry.view.clone(),
                collapsed_group_preview,
                stack_depth,
                expanded,
                entry.is_active,
                presentation,
            );
            entry.item.update(row);
            items.push(entry.item.clone());
            keys.push(RowKey::Notification { id: *id });
        }

        len
    }

    pub(in crate::ui::notifications) fn group_block_len(
        &self,
        key: &Rc<str>,
        ids: &[u32],
    ) -> usize {
        let expanded = self.group_expanded.get(key).copied().unwrap_or(false);
        block_len(expanded, ids.len())
    }

    pub(in crate::ui::notifications) fn remove_block(&mut self, start: usize, len: usize) {
        if len == 0 {
            return;
        }
        // Store and key vectors must change in the same window
        self.store
            .splice(start as u32, len as u32, &[] as &[RowItem]);
        self.current_keys.drain(start..start + len);
    }

    pub(in crate::ui::notifications) fn insert_block(
        &mut self,
        start: usize,
        items: &[RowItem],
        keys: &[RowKey],
    ) -> usize {
        if items.is_empty() {
            return 0;
        }
        // GTK accepts RowItem directly and takes its own references
        self.store.splice(start as u32, 0, items);
        self.current_keys.splice(start..start, keys.iter().cloned());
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

pub(in crate::ui::notifications) fn common_prefix_suffix(
    current: &[RowKey],
    next: &[RowKey],
) -> (usize, usize) {
    // Compute shared prefix and suffix so splices touch only the changed window
    let prefix = current
        .iter()
        .zip(next.iter())
        .take_while(|(left, right)| left == right)
        .count();

    let suffix_limit = current.len().min(next.len()).saturating_sub(prefix);
    let suffix = current
        .iter()
        .rev()
        .zip(next.iter().rev())
        .take(suffix_limit)
        .take_while(|(left, right)| left == right)
        .count();

    (prefix, suffix)
}

#[cfg(test)]
#[path = "tests/blocks.rs"]
mod tests;
