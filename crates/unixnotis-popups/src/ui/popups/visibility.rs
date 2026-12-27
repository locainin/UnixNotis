use std::collections::HashSet;

use super::super::window::refresh_popup_input_region;
use super::super::UiState;
use gtk::prelude::*;
use tracing::{debug, warn};
use unixnotis_core::Config;

use crate::dbus::UiCommand;
use crate::ui::entry::try_send_command;

impl UiState {
    pub(in super::super) fn update_popup_visibility(&mut self, force_region_refresh: bool) {
        // Visibility contract is driven strictly by configured max_visible count
        let max_visible = self.config.popups.max_visible;

        // A zero limit naturally clears the visible slice and hides the window
        let desired_visible = self
            .popup_order
            .iter()
            .take(visible_popup_target(self.popup_order.len(), max_visible))
            .copied()
            .collect::<Vec<u32>>();
        let stack_changed = self.apply_visible_popups(desired_visible);
        // Window visibility follows the rows GTK actually represents, not just the
        // logical popup order that was requested upstream
        let window_changed =
            set_window_visible_if_changed(&self.popup_window, !self.visible_popups.is_empty());
        if needs_input_region_refresh(force_region_refresh, stack_changed, window_changed) {
            refresh_popup_input_region(
                &self.popup_window,
                &self.popup_stack,
                &self.popup_input_region,
            );
        }
        debug!(
            visible = self.visible_popups.len(),
            total = self.popup_order.len(),
            "popup visibility updated"
        );
    }

    pub(in super::super) fn refresh_after_config_reload(&mut self, previous: &Config) {
        // A placement or policy edit must not discard drafts or armed confirmations
        if card_settings_changed(previous, &self.config) {
            // Reload only changes the visible prefix length, never the popup order
            let retained = self
                .visible_popups
                .len()
                .min(self.config.popups.max_visible);
            for index in 0..retained {
                self.rebuild_materialized_popup(self.visible_popups[index]);
            }
        } else if previous.popups.max_visible == self.config.popups.max_visible
            && !self.visible_popups.iter().any(|id| {
                self.popups
                    .get(id)
                    .is_some_and(|entry| entry.icons_changed(self.icon_source_generation))
            })
        {
            // The window handles placement and pointer changes without restacking cards
            return;
        }
        // Newly visible rows are built directly from the accepted configuration
        self.update_popup_visibility(true);
    }

    fn apply_visible_popups(&mut self, desired_visible: Vec<u32>) -> bool {
        // Leaving the visible slice drops widget trees so overflow stays lightweight
        let previous_visible = std::mem::take(&mut self.visible_popups);
        let restack_ids = visible_popup_restack_ids(&previous_visible, &desired_visible);
        let mut stack_changed = false;
        let mut applied_visible = Vec::with_capacity(desired_visible.len());
        let mut newly_materialized = Vec::new();
        for id in &previous_visible {
            if desired_visible.contains(id) {
                // Rows that stay visible keep their current widgets
                continue;
            }
            self.dematerialize_popup(*id);
            stack_changed = true;
        }

        // Attach or move only the rows that actually changed order
        let mut previous_revealer: Option<gtk::Revealer> = None;
        for id in &desired_visible {
            let Some(current) = self.popups.get(id) else {
                warn!(id, "popup marked visible but entry is missing");
                continue;
            };
            let was_materialized = current.is_materialized();
            if !was_materialized {
                self.materialize_popup(*id);
            } else if current.icons_changed(self.icon_source_generation) {
                // Already visible rows can be absent from a refreshed candidate list
                stack_changed |= self.rebuild_materialized_popup(*id);
            }
            let Some(entry) = self.popups.get(id) else {
                continue;
            };
            let Some(widgets) = &entry.widgets else {
                warn!(id, "popup marked visible but revealer is missing");
                continue;
            };

            let revealer = &widgets.revealer;
            let needs_attach = revealer.parent().is_none();
            if needs_attach {
                // Freshly materialized rows enter the stack once before reveal state is flipped
                self.popup_stack
                    .insert_child_after(revealer, previous_revealer.as_ref());
                stack_changed = true;
            } else if restack_ids.contains(id) {
                self.popup_stack
                    .reorder_child_after(revealer, previous_revealer.as_ref());
                stack_changed = true;
            }

            previous_revealer = Some(revealer.clone());
            if !was_materialized {
                // Materialization is complete only after the row joins the live stack
                try_send_command(
                    &self.command_tx,
                    UiCommand::Materialized(entry.notification.key()),
                );
                newly_materialized.push(entry.notification.key());
            }
            applied_visible.push(*id);
        }

        // Visible rows get their final reveal state after the stack order is correct
        for id in &applied_visible {
            let Some(widgets) = self.popups.get(id).and_then(|entry| entry.widgets.as_ref()) else {
                continue;
            };
            let root = &widgets.root;
            let revealer = &widgets.revealer;
            if !root.is_visible() {
                root.set_visible(true);
                stack_changed = true;
            }
            if !revealer.reveals_child() {
                revealer.set_reveal_child(true);
                stack_changed = true;
            }
            if !root.has_css_class("unixnotis-popup-visible") {
                root.add_css_class("unixnotis-popup-visible");
            }
        }

        self.visible_popups = applied_visible;
        for key in newly_materialized {
            self.schedule_popup_hide(key);
        }
        stack_changed
    }
}

// Only settings consumed while constructing a GTK card require a new widget tree
fn card_settings_changed(previous: &Config, current: &Config) -> bool {
    let old = &previous.popups;
    let new = &current.popups;
    old.layout != new.layout
        || old.title_lines != new.title_lines
        || old.body_lines != new.body_lines
        || old.timestamp_visible != new.timestamp_visible
        || old.avatar_size != new.avatar_size
        || old.thumbnail_size != new.thumbnail_size
        || old.text_spacing != new.text_spacing
        || old.image_spacing != new.image_spacing
        || old.image_placement != new.image_placement
        || old.max_primary_actions != new.max_primary_actions
        || old.transition != new.transition
        || old.transition_duration_ms != new.transition_duration_ms
        || previous.panel.reduced_motion != current.panel.reduced_motion
        || previous.theme.notification_corners != current.theme.notification_corners
        || previous.theme.notification_decoration != current.theme.notification_decoration
}

fn set_window_visible_if_changed(window: &gtk::ApplicationWindow, visible: bool) -> bool {
    if window.is_visible() == visible {
        return false;
    }
    window.set_visible(visible);
    true
}

pub(super) const fn needs_input_region_refresh(
    force_region_refresh: bool,
    stack_changed: bool,
    window_changed: bool,
) -> bool {
    force_region_refresh || stack_changed || window_changed
}

pub(super) fn visible_popup_target(total_popups: usize, max_visible: usize) -> usize {
    // Visible slice can never exceed the number of known popups
    total_popups.min(max_visible)
}

pub(super) fn visible_popup_restack_ids(
    previous_visible: &[u32],
    desired_visible: &[u32],
) -> HashSet<u32> {
    // Replayed visibility events need no temporary ordering buffer
    if desired_visible == previous_visible {
        return HashSet::new();
    }
    // Work on a local order copy so move decisions stay deterministic and testable
    let mut working = previous_visible.to_vec();
    let mut moved = HashSet::new();

    for (target_index, id) in desired_visible.iter().copied().enumerate() {
        let Some(current_index) = working.iter().position(|current| *current == id) else {
            // New ids need one attach at their final slot
            working.insert(target_index, id);
            moved.insert(id);
            continue;
        };

        if current_index == target_index {
            // Rows already in the right slot do not need another GTK reorder
            continue;
        }

        // Move only the row that is actually out of place
        let moved_id = working.remove(current_index);
        working.insert(target_index, moved_id);
        moved.insert(id);
    }

    // Return only rows that need a GTK attach or reorder call
    moved
}

#[cfg(test)]
#[path = "tests/visibility.rs"]
mod tests;
