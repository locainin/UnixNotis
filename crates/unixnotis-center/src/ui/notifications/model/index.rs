//! Group members follow the active order first, then the history order

use std::collections::HashSet;
use std::rc::Rc;

use super::types::NotificationList;

impl NotificationList {
    pub(in crate::ui::notifications) fn index_remove(&mut self, key: &Rc<str>, id: u32) {
        if let Some(ids) = self.grouped_cache.get_mut(key) {
            ids.retain(|entry| *entry != id);
            if ids.is_empty() {
                self.grouped_cache.remove(key);
            }
        }
    }

    pub(in crate::ui::notifications) fn index_archive(&mut self, key: &Rc<str>, id: u32) {
        let ids = self.grouped_cache.entry(key.clone()).or_default();
        // Remove the old position before searching the boundary between live and closed rows
        ids.retain(|entry| *entry != id);
        let first_closed = ids.partition_point(|other| self.entries[other].is_active);
        ids.insert(first_closed, id);
    }

    pub(in crate::ui::notifications) fn collect_group_order(&self, out: &mut Vec<Rc<str>>) {
        // Reuse the caller buffer because this path runs on every filtered rebuild
        out.clear();
        let mut seen = HashSet::with_capacity(self.grouped_cache.len());
        for id in self.active_order.iter().chain(self.history_order.iter()) {
            let Some(entry) = self.entries.get(id) else {
                continue;
            };
            // A failed search must also mark the group seen or every hidden row
            // will trigger another scan of the entire group
            let key = &entry.app_key;
            if seen.insert(key)
                && self
                    .grouped_cache
                    .get(key)
                    .is_some_and(|ids| self.group_has_visible_entries(ids))
            {
                out.push(key.clone());
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/index.rs"]
mod tests;
