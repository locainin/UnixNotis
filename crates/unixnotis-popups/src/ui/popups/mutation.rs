//! Popup list mutation and materialization

use gtk::prelude::*;
use tracing::debug;
use unixnotis_core::{NotificationKey, NotificationView};

use super::super::entry::{try_send_command, PopupEntry};
use super::super::UiState;
use crate::dbus::UiCommand;

impl UiState {
    pub(in crate::ui) fn add_popup(&mut self, notification: NotificationView) {
        // Unlike an update, a repeated add cannot replace a same-generation payload
        if self
            .popups
            .get(&notification.id)
            .is_some_and(|entry| entry.notification.generation == notification.generation)
        {
            return;
        }
        self.update_popup(notification, true);
    }

    pub(super) fn popup_was_hidden(&self, key: NotificationKey) -> bool {
        self.hidden_popups
            .get(&key.id)
            .is_some_and(|generation| *generation >= key.generation)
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
        let key = notification.key();
        let id = key.id;
        // Delayed updates, including suppressions, cannot roll back either lifecycle
        if self.popup_was_hidden(key)
            || self
                .popups
                .get(&id)
                .is_some_and(|entry| entry.notification.generation > key.generation)
        {
            return false;
        }
        self.hidden_popups.remove(&id);
        if !show_popup {
            self.remove_popup_internal(id, refresh_visibility);
            return false;
        }

        let Some(entry) = self.popups.get_mut(&id) else {
            // Adds and late updates both queue plain data until the visible slice is known
            let mut entry = PopupEntry::queued(notification);
            if refresh_visibility {
                self.reuse_displaced_card(&mut entry);
            }
            self.popups.insert(id, entry);
            // A seed installs its complete order after all rows are reconciled
            if refresh_visibility {
                self.popup_order.push_front(id);
                self.update_popup_visibility(false);
            }
            debug!(id, total = self.popups.len(), "popup inserted");
            return false;
        };

        let new_generation = entry.notification.generation != key.generation;
        if !new_generation {
            // Delivery acknowledgements and the remaining lifetime change between pulls
            // Neither invalidates the live editor or restarts the local timeout
            entry.notification.popup_decision.delivery_stage =
                notification.popup_decision.delivery_stage;
            entry.notification.popup_hide_after_ms = notification.popup_hide_after_ms;
        }
        let same_payload = !new_generation && entry.notification == notification;
        let current_icons =
            !self.icon_sources_dirty.get() && !entry.icons_changed(self.icon_source_generation);
        if same_payload && current_icons {
            if refresh_visibility {
                // Duplicate signals can repair a lost acknowledgement, but a snapshot
                // must not re-acknowledge every unchanged card
                if entry.is_materialized() {
                    try_send_command(&self.command_tx, UiCommand::Materialized(key));
                }
                // A queued duplicate may now enter the visible slice
                self.update_popup_visibility(false);
            }
            return false;
        }
        if new_generation {
            // Even queued rows may have a running timer from an earlier appearance
            entry.clear_hide_state();
        }
        if let Some(widgets) = entry
            .widgets
            .as_ref()
            .filter(|_| current_icons && reusable_content(&entry.notification, &notification))
        {
            // A reused controller gets no second enter. Its latest state also covers a queued leave
            let hovered = widgets
                .rendered
                .hover
                .as_ref()
                .is_some_and(|state| state.get().1);
            widgets.rendered.refresh(&notification);
            widgets.report_materialization(key, &self.popup_window, &self.command_tx);
            entry.notification = notification;
            // Reflow can change the input region, but the visible order and GTK roots remain stable
            if refresh_visibility {
                super::super::window::refresh_popup_input_region(
                    &self.popup_window,
                    &self.popup_stack,
                    &self.popup_input_region,
                );
            }
            if new_generation {
                self.schedule_popup_hide(key);
                if hovered {
                    self.pause_popup_hide(key);
                }
            }
            return true;
        }
        if !same_payload {
            // A new payload must pass the current reply policy and own a fresh submission target
            if let Some(widgets) = &mut entry.widgets {
                widgets.reply = None;
            }
            entry.notification = notification;
        }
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
        if self
            .popups
            .get(&key.id)
            .is_some_and(|entry| entry.notification.key() == key)
        {
            self.remove_popup_internal(key.id, true);
        } else if self.hidden_popups.get(&key.id) == Some(&key.generation) {
            // An older close must not clear the current generation's timeout marker
            self.hidden_popups.remove(&key.id);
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
            if let Some(widgets) = entry.widgets {
                // The existing child-revealed handler detaches the row when hiding finishes
                widgets.revealer.set_reveal_child(false);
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
        self.hidden_popups.insert(key.id, key.generation);
        self.remove_popup_internal(key.id, true);
    }

    pub(super) fn rebuild_materialized_popup(&mut self, id: u32) -> bool {
        // The builder needs mutable icon caches, so borrow the payload from a detached entry
        let Some(mut entry) = self.popups.remove(&id) else {
            return false;
        };
        let Some(widgets) = &mut entry.widgets else {
            self.popups.insert(id, entry);
            return false;
        };

        let old_root = &widgets.root;
        let revealer = &widgets.revealer;
        let had_focus = widgets
            .reply
            .as_ref()
            .is_some_and(|editor| editor.root.focus_child().is_some());
        let (new_root, rendered) = self.build_popup_root(&entry.notification, &mut widgets.reply);
        let was_visible = old_root.is_visible();
        let rebuilt_visible_row = was_visible || revealer.reveals_child();
        if was_visible {
            new_root.set_visible(true);
        }
        if old_root.has_css_class("unixnotis-popup-visible") {
            new_root.add_css_class("unixnotis-popup-visible");
        }
        // Preserve the revealer and timer while rebuilding configured content and decoration
        self.configure_popup_revealer(revealer, &new_root, &entry.notification);
        widgets.rendered = rendered;
        widgets.root = new_root;
        widgets.icon_source_generation = self.icon_source_generation;
        if had_focus {
            if let Some(editor) = &widgets.reply {
                editor.input.grab_focus();
            }
        }
        widgets.report_materialization(
            entry.notification.key(),
            &self.popup_window,
            &self.command_tx,
        );
        self.popups.insert(id, entry);
        rebuilt_visible_row
    }

    fn reuse_displaced_card(&mut self, incoming: &mut PopupEntry) {
        // A fresh insertion at capacity pushes exactly one card into the backlog
        if self.visible_popups.len() != self.config.popups.max_visible
            || self.icon_sources_dirty.get()
        {
            return;
        }
        let Some(old) = self
            .visible_popups
            .last()
            .and_then(|id| self.popups.get_mut(id))
        else {
            return;
        };
        if old.hide_timer_is_paused()
            || old.icons_changed(self.icon_source_generation)
            || !reusable_content(&old.notification, &incoming.notification)
        {
            return;
        }
        let Some(widgets) = &old.widgets else { return };
        // Never retarget a press, hover or keyboard interaction to another notification
        if widgets.root.state_flags().intersects(
            gtk::StateFlags::PRELIGHT | gtk::StateFlags::ACTIVE | gtk::StateFlags::FOCUS_WITHIN,
        ) {
            return;
        }
        // Reset the transition off the stack so the incoming card still animates in full
        self.popup_stack.remove(&widgets.revealer);
        widgets.revealer.set_reveal_child(false);
        widgets.rendered.refresh(&incoming.notification);
        widgets
            .visibility
            .bind_generation(incoming.notification.key());
        incoming.widgets = old.widgets.take();
    }

    pub(super) fn materialize_popup(&mut self, id: u32) {
        // Building a card mutates the icon caches, so move the entry out during construction
        if let Some(mut entry) = self.popups.remove(&id) {
            entry.widgets = Some(Box::new(self.build_popup_widgets(&entry.notification)));
            self.popups.insert(id, entry);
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
        let Some(widgets) = entry.widgets.take() else {
            return;
        };
        let root = widgets.root;
        let revealer = widgets.revealer;
        // Hidden overflow rows should not retain GTK trees or CSS state
        root.remove_css_class("unixnotis-popup-visible");
        root.set_visible(false);
        revealer.set_reveal_child(false);
        if revealer.parent().is_some() {
            self.popup_stack.remove(&revealer);
        }
    }
}

// Action and reply closures own their original generation. Only plain cards can rebind
// their dismissal and hover handlers while retaining the identity and media widgets
fn reusable_content(old: &NotificationView, next: &NotificationView) -> bool {
    use unixnotis_ui::presentation::has_visible_text;
    old.actions.is_empty()
        && next.actions.is_empty()
        && !old.inline_reply.available
        && !next.inline_reply.available
        && old.inline_reply_policy == next.inline_reply_policy
        && old.attribution == next.attribution
        && old.app_name == next.app_name
        && old.category == next.category
        && old.urgency == next.urgency
        && has_visible_text(&old.summary) == has_visible_text(&next.summary)
        && has_visible_text(&old.body) == has_visible_text(&next.body)
        && old.card.progress.is_some() == next.card.progress.is_some()
        && next.card
            == unixnotis_core::NotificationCard {
                progress: next.card.progress,
                ..old.card.clone()
            }
        && old.image == next.image
}
