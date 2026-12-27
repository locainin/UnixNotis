//! Panel presentation updates applied after a configuration reload

use gtk::prelude::*;
use unixnotis_core::{css::hooks, Config, PanelConfig, PanelDebugLevel};

use crate::ui::{notifications, panel, UiState};

impl UiState {
    pub(in crate::ui) fn apply_reloaded_panel(&mut self, config: &Config) {
        let old = &self.config.panel;
        let new = &config.panel;
        if old.clock != new.clock || old.title != new.title || old.subtitle != new.subtitle {
            self.clock_due = self.panel.refresh_heading(new);
        }
        if old.count_format != new.count_format
            || old.filtered_count_format != new.filtered_count_format
        {
            self.last_count = None;
        }
        self.apply_reloaded_actions(new);
        if old.reduced_motion != new.reduced_motion
            || old.reveal_duration_ms != new.reveal_duration_ms
        {
            panel::motion::apply_motion(&self.panel, new);
        }
        self.auto_close.apply(
            new,
            &self.command_tx,
            &self.event_tx,
            &self.panel_visible_flag,
        );
        let activity = &self.panel.header.activity;
        activity.root.set_visible(new.activity_strip);
        if !new.activity_strip {
            activity.reset_selection();
            self.list.set_time_slice(None);
        }
        self.panel.header.count.set_visible(new.count_visible);
        if old.widgets_collapsed != new.widgets_collapsed {
            self.set_widgets_collapsed(new.widgets_collapsed);
        }
        self.panel
            .header
            .search
            .entry
            .set_placeholder_text(Some(&new.search_placeholder));
        self.panel
            .header
            .search
            .magnifier
            .set_icon_name(Some(&new.search_magnifier_icon));
        self.panel
            .header
            .search
            .clear_button
            .set_visible(!self.panel.header.search.entry.text().is_empty());
        // Preserve manual search changes across unrelated theme edits
        if old.search_visible != new.search_visible {
            panel::header::search::set_search_open(
                &self.panel.header.actions.search_toggle,
                &self.panel.header.search.revealer,
                &self.panel.header.search.entry,
                self.search_toggle_guard.as_ref(),
                new.search_visible,
            );
            if !new.search_visible {
                self.list.set_filter_query("");
            }
        }
        self.panel
            .header
            .action_row
            .set_visible(new.action_row_visible);
        self.apply_reloaded_sections(new);
        panel::body::apply_widget_density(
            &self.panel.sections.widget_stack,
            &self.panel.sections.quick_controls,
            &self.panel.sections.media_container,
            &config.widgets,
        );
        self.log_debug(PanelDebugLevel::Info, || {
            "panel config applied after reload".to_string()
        });
    }

    fn apply_reloaded_actions(&self, new: &PanelConfig) {
        let old = &self.config.panel;
        let menu_changed = old.dnd_menu_triggers != new.dnd_menu_triggers
            || old.dnd_menu_choices != new.dnd_menu_choices;
        // Rebuilding the popover closes an open menu and discards its focused choice
        if menu_changed {
            self.dnd_duration_menu.apply_config(new);
        }
        // The DND tooltip also reflects the enabled menu triggers
        if menu_changed
            || old.actions_in_header != new.actions_in_header
            || old.action_order != new.action_order
            || old.clear_button_placement != new.clear_button_placement
            || old.clear_action != new.clear_action
            || old.close_action != new.close_action
            || old.dnd_action != new.dnd_action
            || old.focus_action != new.focus_action
            || old.search_action != new.search_action
        {
            panel::apply::apply_reloaded_panel_chrome(&self.panel, new);
        }
    }

    fn apply_reloaded_sections(&self, new: &PanelConfig) {
        let sections = &self.panel.sections;
        sections
            .notification_header
            .set_label(&new.recent_notifications_label);
        sections.notification_header.set_visible(
            new.notification_section_visible && !new.recent_notifications_label.is_empty(),
        );
        sections
            .notification_header_row
            .set_visible(panel::body::notification_header_row_visible(new));
        for (header, text) in [
            (&sections.toggle_section_header, &new.quick_actions_label),
            (&sections.stat_section_header, &new.system_status_label),
            (&sections.card_section_header, &new.cards_label),
            (&sections.footer, &new.footer_label),
        ] {
            header.set_label(text);
            header.set_visible(!text.is_empty());
        }
        panel::set_class_state(
            &sections.notification_container,
            hooks::panel_shell::RECENT_SECTION,
            new.notification_section_visible,
        );
        sections.scroller.set_vexpand(new.notification_list_expand);
        sections
            .notification_container
            .set_vexpand(new.notification_list_expand);
        if new.section_order != self.config.panel.section_order {
            panel::apply::apply_reloaded_body_order(&self.panel, &new.section_order);
        }
        if new.widget_order != self.config.panel.widget_order {
            self.apply_widget_order(&new.widget_order);
        }
    }

    pub(super) fn apply_reloaded_geometry(&mut self, config: &Config) -> Option<i32> {
        let old = &self.config.panel;
        let new = &config.panel;
        let monitor_changed =
            old.output != new.output || old.respect_work_area != new.respect_work_area;
        if monitor_changed {
            // Never size a new output with the previous monitor's reserved margins
            self.work_area = None;
            if new.respect_work_area {
                crate::ui::hyprland::refresh_reserved_work_area(
                    new.output.clone(),
                    self.event_tx.clone(),
                );
            }
        }
        let resize = monitor_changed
            || old.width != new.width
            || old.height != new.height
            || old.height_override != new.height_override
            || old.anchor != new.anchor
            || old.margin != new.margin
            || old.keyboard_interactivity != new.keyboard_interactivity
            || old.fit_content != new.fit_content;
        resize.then(|| panel::geometry::configure_window(&self.panel, config, self.work_area))
    }

    pub(in crate::ui) fn apply_list_config_after_reload(&mut self) {
        self.list
            .apply_config(&notifications::NotificationListConfig::from(&self.config));
        // Empty-state placement depends on both list settings and current widget visibility
        self.sync_widget_visibility();
    }
}
