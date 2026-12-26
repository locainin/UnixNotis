//! Notification history storage with ordering
//!
//! Kept in a dedicated module so store.rs can focus on active notifications
//! and cross-cutting policy decisions

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Weak};

use crate::store::model::PopupState;
use unixnotis_core::{Notification, NotificationKey, NotificationView};

struct HistoryEntry {
    notification: Arc<Notification>,
    // Weak source identity supports race-safe cleanup without retaining live payloads
    source: Weak<Notification>,
}

pub(in crate::store) struct HistoryStore {
    entries: HashMap<u32, HistoryEntry>,
    order: VecDeque<u32>,
}

impl HistoryStore {
    pub(in crate::store) fn new() -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub(in crate::store) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(in crate::store) fn contains(&self, id: &u32) -> bool {
        self.entries.contains_key(id)
    }

    pub(in crate::store) fn get(&self, id: &u32) -> Option<&Arc<Notification>> {
        self.entries.get(id).map(|entry| &entry.notification)
    }

    pub(in crate::store) fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }

    pub(in crate::store) fn list_views(
        &self,
        popup_states: &HashMap<NotificationKey, PopupState>,
    ) -> Vec<NotificationView> {
        let mut views = Vec::with_capacity(self.entries.len());
        for id in self.order.iter().rev() {
            if let Some(entry) = self.entries.get(id) {
                let mut view = entry.notification.to_list_view();
                if let Some(state) = popup_states.get(&entry.notification.key()) {
                    view.popup_decision.clone_from(&state.decision);
                }
                views.push(view);
            }
        }
        views
    }

    pub(in crate::store) fn contains_generation(&self, key: NotificationKey) -> bool {
        self.entries
            .get(&key.id)
            .is_some_and(|entry| entry.notification.generation == key.generation)
    }

    pub(in crate::store) fn remove(&mut self, id: &u32) -> Option<Arc<Notification>> {
        let removed = self.entries.remove(id).map(|entry| entry.notification);
        if removed.is_some() {
            // Removal is infrequent compared to insertion; pay the cost here to keep order clean
            self.order.retain(|entry| entry != id);
        }
        removed
    }

    pub(in crate::store) fn remove_generation(
        &mut self,
        key: NotificationKey,
    ) -> Option<Arc<Notification>> {
        // Numeric IDs can be reused, so history removal must compare the committed generation
        self.contains_generation(key)
            .then(|| self.remove(&key.id))
            .flatten()
    }

    pub(in crate::store) fn insert(
        &mut self,
        source: &Arc<Notification>,
        max_entries: usize,
    ) -> Option<NotificationKey> {
        // Store a compact payload and preserve source identity for late reply cleanup
        let id = source.id;
        let entry = HistoryEntry {
            notification: Arc::new(source.to_history()),
            source: Arc::downgrade(source),
        };
        let replaced = self.entries.insert(id, entry);
        if replaced.is_some() {
            self.order.retain(|entry| *entry != id);
        }
        self.order.push_back(id);

        // Reload trims before accepting new entries, so insertion displaces at most one
        if self.entries.len() > max_entries {
            return self.pop_oldest();
        }
        replaced.map(|entry| entry.notification.key())
    }

    pub(in crate::store) fn pop_oldest(&mut self) -> Option<NotificationKey> {
        let oldest = self.order.pop_front()?;
        self.entries
            .remove(&oldest)
            .map(|entry| entry.notification.key())
    }

    pub(in crate::store) fn remove_if_source(
        &mut self,
        id: u32,
        expected: &Arc<Notification>,
    ) -> Option<Arc<Notification>> {
        let source_matches = self
            .entries
            .get(&id)
            .and_then(|entry| entry.source.upgrade())
            .is_some_and(|source| Arc::ptr_eq(&source, expected));
        if !source_matches {
            return None;
        }
        self.remove(&id)
    }
}
