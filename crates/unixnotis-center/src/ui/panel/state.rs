//! Panel content and daemon-state synchronization

use gtk::prelude::*;
use unixnotis_core::{hooks::panel_shell, PanelConfig};

use crate::ui::{notifications::NotificationCounts, UiState};

// Return whether the class changed so refresh scheduling can respond to transitions
pub(in crate::ui) fn set_class_state(
    widget: &impl IsA<gtk::Widget>,
    class: &str,
    enabled: bool,
) -> bool {
    if widget.has_css_class(class) == enabled {
        return false;
    }
    if enabled {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
    true
}

impl UiState {
    pub(in crate::ui) fn connect_panel_state_classes(&self) {
        // The list starts empty before the daemon sends its first snapshot
        self.panel.root.add_css_class(panel_shell::EMPTY);
        self.panel
            .root
            .connect_state_flags_changed(|root, previous| {
                // Moving focus between controls keeps GTK's focus-within flag set
                let focused = root.state_flags().contains(gtk::StateFlags::FOCUS_WITHIN);
                if focused != previous.contains(gtk::StateFlags::FOCUS_WITHIN) {
                    set_class_state(root, panel_shell::FOCUSED, focused);
                }
            });
    }

    pub const fn panel_is_visible(&self) -> bool {
        self.panel_visible
    }

    pub(in crate::ui) const fn has_any_widgets(&self) -> bool {
        self.volume.is_some()
            || self.brightness.is_some()
            || self.toggles.is_some()
            || self.stats.is_some()
            || self.cards.is_some()
            || (self.media.is_some() && self.config.media.enabled)
    }

    pub(in crate::ui) fn set_widgets_collapsed(&self, collapsed: bool) {
        let toggle = &self.panel.header.actions.focus_toggle;
        // Config changes bypass the user click cooldown and must not queue a second change
        if toggle.is_active() != collapsed {
            toggle.block_signal(&self.widget_toggle_handler);
            toggle.set_active(collapsed);
            toggle.unblock_signal(&self.widget_toggle_handler);
        }
        self.sync_widget_visibility();
    }

    pub(in crate::ui) fn sync_widget_visibility(&self) {
        let expanded = !self.panel.header.actions.focus_toggle.is_active();
        self.panel
            .sections
            .widget_revealer
            .set_reveal_child(expanded);
        self.list
            .set_empty_layout(expanded && self.has_any_widgets());
    }

    pub(in crate::ui) fn update_state(&mut self, state: unixnotis_core::ControlState) {
        // Dropping the old countdown removes its source unless GLib already stopped it
        drop(self.dnd_expiration_source.take());

        // Avoid re-entrant DND toggles while applying daemon state
        self.dnd_guard.set(true);
        self.panel
            .header
            .actions
            .dnd_toggle
            .set_active(state.dnd_enabled);
        self.dnd_guard.set(false);
        // Apply the theme state only after the daemon confirms a change
        set_class_state(&self.panel.root, panel_shell::DND, state.dnd_enabled);
        let expires_at = state
            .dnd_enabled
            .then_some(state.dnd_expires_at)
            .filter(|expires_at| *expires_at > 0)
            .unwrap_or(0);
        super::header::dnd::update_dnd_status(&self.panel.header.actions.dnd_status, expires_at);
        if expires_at > 0 {
            self.dnd_expiration_source = Some(super::header::dnd::start_dnd_countdown(
                &self.panel.header.actions.dnd_status,
                expires_at,
            ));
        }
    }

    pub(in crate::ui) fn refresh_counts(&mut self) {
        if !self.panel_visible {
            // Skip label updates while hidden to avoid unnecessary UI work
            // Counts are refreshed on the next open to keep the header accurate
            return;
        }
        if self.config.panel.activity_strip {
            self.panel
                .header
                .activity
                .refresh(self.list.arrival_times());
        }
        // Search and activity filters affect the panel even with the count label hidden
        let counts = self.list.notification_counts();
        set_class_state(&self.panel.root, panel_shell::EMPTY, counts.matching == 0);
        set_class_state(
            &self.panel.root,
            panel_shell::HAS_CRITICAL,
            counts.has_critical,
        );
        if !self.config.panel.count_visible || self.last_count == Some(counts) {
            return;
        }
        self.last_count = Some(counts);
        self.panel
            .header
            .count
            .set_text(&format_counts(&self.config.panel, counts));
    }
}

fn format_counts(config: &PanelConfig, counts: NotificationCounts) -> String {
    let template = if counts.filter_active {
        &config.filtered_count_format
    } else {
        &config.count_format
    };
    // Common counter formats need only one allocation when the count changes
    match template.as_str() {
        "{total}" => counts.total.to_string(),
        "{matching}" => counts.matching.to_string(),
        "{matching} / {total}" => format!("{} / {}", counts.matching, counts.total),
        custom => custom
            .replace("{matching}", &counts.matching.to_string())
            .replace("{total}", &counts.total.to_string()),
    }
}

#[cfg(test)]
#[path = "tests/state.rs"]
mod tests;
