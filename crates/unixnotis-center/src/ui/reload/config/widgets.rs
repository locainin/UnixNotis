//! Widget, list, and refresh updates applied after configuration reload

use crate::ui::{notifications, UiState};

impl UiState {
    pub(in crate::ui) fn apply_list_config_after_reload(&mut self) {
        // Menu inputs and typed deadlines are live configuration like the surrounding actions
        self.dnd_duration_menu.apply_config(&self.config.panel);
        self.list
            .apply_config(&notifications::NotificationListConfig::from(&self.config));
        // Empty-state placement depends on both list settings and current widget visibility
        self.sync_widget_visibility();
    }

    pub(super) fn finish_reload_runtime(&mut self) {
        if self.config.panel.respect_work_area {
            // Clearing the cache prevents stale compositor margins from surviving reload
            self.work_area = None;
            // Work area is refreshed after reload so compositor margins can update one more time
            crate::ui::hyprland::refresh_reserved_work_area(
                self.config.panel.output.clone(),
                self.event_tx.clone(),
            );
        }
    }
}
