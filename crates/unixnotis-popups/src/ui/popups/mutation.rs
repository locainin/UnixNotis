//! Popup list mutation and materialization

use gtk::prelude::*;
use tracing::debug;
use unixnotis_core::{NotificationKey, NotificationView};

use super::super::entry::{try_send_command, PopupEntry};
use super::super::UiState;
use crate::dbus::UiCommand;

pub(super) fn incoming_generation_is_stale(existing: Option<u64>, incoming: u64) -> bool {
    existing.is_some_and(|generation| generation > incoming)
}

pub(super) fn generation_matches(existing: Option<u64>, expected: u64) -> bool {
    existing.is_some_and(|generation| generation == expected)
}

pub(super) fn popup_payload_is_unchanged(
    existing: &NotificationView,
    incoming: &NotificationView,
) -> bool {
    existing == incoming
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct VisiblePopupUpdate {
    // True when stack order, materialization, or reveal state changed
    pub(super) stack_changed: bool,
}

impl UiState {
    pub(in crate::ui) fn add_popup(&mut self, notification: NotificationView) {
        // Runtime insert path keeps one place for add semantics
        self.add_popup_internal(notification, true);
    }

    pub(super) fn add_popup_internal(
        &mut self,
        notification: NotificationView,
        refresh_visibility: bool,
    ) {
        let id = notification.id;
        let key = notification.key();
        if self.hidden_popups.contains(&key) {
            // A local display timeout suppresses duplicate banner updates for this generation
            return;
        }
        if let Some(existing) = self.popups.get(&id) {
            // A later generation always dominates an old or duplicated add event
            if existing.notification.generation >= notification.generation {
                debug!(id, "stale popup insert skipped");
                return;
            }
            self.update_popup_internal(notification, true, refresh_visibility);
            return;
        }

        // A replacement generation starts a fresh popup display lifecycle
        self.hidden_popups.retain(|hidden| hidden.id != id);

        // Hidden overflow rows stay as plain data until they can actually be shown
        self.popups.insert(
            id,
            PopupEntry::queued(notification, self.icon_source_generation),
        );
        self.popup_order.push_front(id);
        if refresh_visibility {
            self.update_popup_visibility(false);
        }
        debug!(id, total = self.popup_order.len(), "popup inserted");
    }

    pub(in crate::ui) fn update_popup(&mut self, notification: NotificationView, show_popup: bool) {
        // Update path can also hide a popup when policy says not to show it
        self.update_popup_internal(notification, show_popup, true);
    }

    pub(super) fn update_popup_internal(
        &mut self,
        notification: NotificationView,
        show_popup: bool,
        refresh_visibility: bool,
    ) -> bool {
        let id = notification.id;
        let existing_generation = self
            .popups
            .get(&id)
            .map(|entry| entry.notification.generation);
        let new_generation = existing_generation != Some(notification.generation);
        if incoming_generation_is_stale(existing_generation, notification.generation) {
            // Reordered older updates cannot roll a popup back
            debug!(
                id,
                generation = notification.generation,
                "stale popup update skipped"
            );
            return false;
        }
        let key = notification.key();
        self.hidden_popups
            .retain(|hidden| hidden.id != id || hidden.generation >= key.generation);
        if self.hidden_popups.contains(&key) {
            // Keep the payload current without reviving a banner the user already saw
            if let Some(entry) = self.popups.get_mut(&id) {
                entry.notification = notification;
            }
            return false;
        }
        if !show_popup {
            // A newer suppressed generation removes any older visible payload for this ID
            self.remove_popup_internal(id, refresh_visibility);
            return false;
        }

        if self.popups.get(&id).is_some_and(|entry| {
            popup_can_skip_rebuild(
                &entry.notification,
                &notification,
                entry.icon_source_generation,
                self.icon_source_generation,
                self.icon_sources_dirty.get(),
            )
        }) {
            // Duplicate payloads do not rebuild a GTK row, but they still repair
            // the daemon acknowledgement if an earlier command was lost
            let is_materialized = self
                .popups
                .get(&id)
                .is_some_and(PopupEntry::is_materialized);
            if is_materialized {
                try_send_command(
                    &self.command_tx,
                    UiCommand::Materialized(notification.key()),
                );
            }
            if refresh_visibility {
                // A queued duplicate may now enter the visible slice
                self.update_popup_visibility(false);
            }
            debug!(
                id,
                generation = notification.generation,
                materialized = is_materialized,
                "unchanged popup update skipped with acknowledgement repair"
            );
            return false;
        }

        let Some(entry) = self.popups.get_mut(&id) else {
            // A late update may be the first local event for this id
            self.add_popup_internal(notification, refresh_visibility);
            return false;
        };
        if new_generation {
            // Even queued rows may have a running timer from an earlier appearance
            entry.clear_hide_state();
        }
        entry.notification = notification;
        entry.icon_source_generation = self.icon_source_generation;
        let rebuilt_visible_row = entry.is_materialized() && self.rebuild_materialized_popup(id);

        if refresh_visibility {
            self.update_popup_visibility(rebuilt_visible_row);
        }
        if rebuilt_visible_row && new_generation {
            // A replacement generation starts a fresh local banner timeout
            self.schedule_popup_hide(key);
        }
        debug!(id, "popup updated");
        rebuilt_visible_row
    }

    pub(in crate::ui) fn remove_popup_if_generation(&mut self, key: NotificationKey) {
        let existing_generation = self
            .popups
            .get(&key.id)
            .map(|entry| entry.notification.generation);
        // A hidden banner may already be absent from the widget map
        // Remove its exact-generation marker when the daemon closes it
        let hidden_marker_removed = self.hidden_popups.remove(&key);
        if generation_matches(existing_generation, key.generation) {
            self.remove_popup_internal(key.id, true);
        } else if hidden_marker_removed {
            debug!(
                id = key.id,
                generation = key.generation,
                "cleared hidden popup marker after close"
            );
        }
    }

    // Batch callers repair the order once after all stale rows have left the map
    pub(super) fn remove_popup_entry(&mut self, id: u32) {
        if let Some(mut entry) = self.popups.remove(&id) {
            entry.clear_hide_state();
            if let Some(revealer) = entry.revealer {
                // The existing child-revealed handler detaches the row when hiding finishes
                revealer.set_reveal_child(false);
            }
        }
    }

    fn remove_popup_internal(&mut self, id: u32, refresh_visibility: bool) {
        self.remove_popup_entry(id);
        self.popup_order.retain(|item| *item != id);
        if refresh_visibility {
            self.update_popup_visibility(false);
        }
        debug!(id, total = self.popup_order.len(), "popup removed");
    }

    pub(in crate::ui) fn hide_popup_if_generation(&mut self, key: NotificationKey) {
        // A pending hide can outlive a daemon reconnect that reuses the same key
        let matches = self.popups.get(&key.id).is_some_and(|entry| {
            entry.notification.key() == key && entry.hide_timer_callback_fired()
        });
        if !matches {
            return;
        }
        // Keep this marker until the generation closes or is replaced
        self.hidden_popups.insert(key);
        self.remove_popup_internal(key.id, true);
    }

    pub(super) fn rebuild_materialized_popup(&mut self, id: u32) -> bool {
        // The builder needs mutable icon caches, so borrow the payload from a detached entry
        let Some(mut entry) = self.popups.remove(&id) else {
            return false;
        };
        let (Some(revealer), Some(old_root)) = (&entry.revealer, &entry.root) else {
            self.popups.insert(id, entry);
            return false;
        };

        let new_root = self.build_popup_root(&entry.notification);
        let was_visible = old_root.is_visible();
        let rebuilt_visible_row = was_visible || revealer.reveals_child();
        if was_visible {
            new_root.set_visible(true);
        }
        if old_root.has_css_class("unixnotis-popup-visible") {
            new_root.add_css_class("unixnotis-popup-visible");
        }
        // Preserve the revealer and timer while rebuilding configured content and decoration
        self.configure_popup_revealer(revealer, &new_root);
        entry.root = Some(new_root);
        entry.icon_source_generation = self.icon_source_generation;
        let key = entry.notification.key();
        try_send_command(&self.command_tx, UiCommand::Materialized(key));
        if let Some(visibility) = &entry.visibility {
            // Replacements reuse one revealer but never reuse its generation identity
            visibility.bind_generation(key);
            visibility.report_if_visible(revealer, &self.popup_window, &self.command_tx);
        }
        self.popups.insert(id, entry);
        rebuilt_visible_row
    }

    pub(super) fn materialize_popup(&mut self, id: u32) {
        // Building a card mutates the icon caches, so move the entry out during construction
        if let Some(entry) = self.popups.remove(&id) {
            let built = self.build_popup_entry(entry);
            self.popups.insert(id, built);
        }
    }

    pub(super) fn dematerialize_popup(&mut self, id: u32) {
        // Hidden rows keep only plain Rust data so backlog size does not scale GTK memory
        let key = self.popups.get(&id).map(|entry| entry.notification.key());
        if let Some(key) = key {
            // Once the card leaves the pointer domain, any active pause must end
            self.resume_popup_hide(key);
        }
        let Some(entry) = self.popups.get_mut(&id) else {
            return;
        };
        let Some(root) = entry.root.take() else {
            entry.revealer = None;
            entry.visibility = None;
            return;
        };
        let Some(revealer) = entry.revealer.take() else {
            entry.visibility = None;
            return;
        };
        entry.visibility = None;
        // Hidden overflow rows should not retain GTK trees or CSS state
        root.remove_css_class("unixnotis-popup-visible");
        root.set_visible(false);
        revealer.set_reveal_child(false);
        if revealer.parent().is_some() {
            self.popup_stack.remove(&revealer);
        }
    }
}

pub(super) fn popup_can_skip_rebuild(
    existing: &NotificationView,
    incoming: &NotificationView,
    entry_icon_source_generation: u64,
    icon_source_generation: u64,
    icon_sources_dirty: bool,
) -> bool {
    popup_payload_is_unchanged(existing, incoming)
        && entry_icon_source_generation == icon_source_generation
        && !icon_sources_dirty
}

#[cfg(test)]
#[path = "tests/mutation.rs"]
mod tests;
