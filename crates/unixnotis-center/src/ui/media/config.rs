//! Media-specific config reload helpers for `UiState`
//!
//! Keeps the main reload module focused on orchestration while this file owns
//! the media shell rebuild rules

use gtk::prelude::*;
use tracing::debug;
use unixnotis_core::Config;

use super::super::UiState;
use super::widget;

impl UiState {
    pub(in crate::ui) fn apply_media_config(&mut self, config: &Config) {
        if !config.media.enabled {
            self.disable_media_widget();
            return;
        }

        let Some(handle) = self.media_handle.as_ref() else {
            self.disable_media_widget();
            tracing::warn!("media runtime not available; restart required to enable media");
            return;
        };

        self.panel.sections.media_container.set_visible(true);
        let panel_width = super::super::panel::geometry::requested_panel_width(&self.panel.root);
        if let Some(media) = self.media.as_mut() {
            if media.matches_layout(&config.media) {
                media.apply_layout(panel_width, &config.media);
                media.set_reduced_motion(config.panel.reduced_motion);
                return;
            }
        }

        // Creation and structural reload use the same shell. Retire old widgets first
        self.clear_media_container();
        let media = widget::MediaWidget::new(
            &self.panel.sections.media_container,
            handle.clone(),
            panel_width,
            &config.media,
        );
        media.set_reduced_motion(config.panel.reduced_motion);
        if let Some(previous) = self.media.take() {
            media.inherit_selection(&previous);
        }
        self.media = Some(media);
    }

    fn disable_media_widget(&mut self) {
        self.panel.sections.media_container.set_visible(false);
        self.clear_media_container();
        self.media = None;
        self.pending_media = None;
        debug!("media disabled");
    }

    fn clear_media_container(&self) {
        // Rebuilds remove old children one by one so GTK releases the shell cleanly
        while let Some(child) = self.panel.sections.media_container.first_child() {
            self.panel.sections.media_container.remove(&child);
        }
    }
}

#[cfg(test)]
#[path = "tests/config.rs"]
mod tests;
