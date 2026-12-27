//! Keep stateful widget sections mounted across unrelated configuration changes

use std::time::{Duration, Instant};

use gtk::prelude::*;
use unixnotis_core::{SliderWidgetConfig, WidgetsConfig};

use super::widgets::{
    apply_grid_layout, cards::CardGrid, stats::StatGrid, toggles::ToggleGrid, CommandSlider,
};
use super::UiState;

impl UiState {
    pub(super) fn sync_widget_sections(&mut self, previous: Option<&WidgetsConfig>) {
        if previous == Some(&self.config.widgets) {
            return;
        }
        // Return moved controls before a grid or slider can be replaced
        if !self.widget_layout.is_empty() {
            self.restore_widget_layout();
        }
        let sliders_changed = self.sync_sliders(previous);
        let grids_changed = self.sync_grids(previous);
        if !self.config.widgets.rows.is_empty() {
            self.mount_widget_layout();
        }
        if sliders_changed || grids_changed {
            self.restart_refresh_timer();
        }
    }

    fn sync_sliders(&mut self, previous: Option<&WidgetsConfig>) -> bool {
        let config = &self.config.widgets;
        let controls = &self.panel.sections.quick_controls;
        let volume_changed = previous.is_none_or(|old| old.volume != config.volume);
        let brightness_changed = previous.is_none_or(|old| old.brightness != config.brightness);
        if volume_changed {
            replace_slider(
                &mut self.volume,
                controls,
                &config.volume,
                "unixnotis-quick-slider-volume",
                None,
            );
        }
        if brightness_changed {
            replace_slider(
                &mut self.brightness,
                controls,
                &config.brightness,
                "unixnotis-quick-slider-brightness",
                self.volume.as_ref(),
            );
        }
        controls.set_visible(self.volume.is_some() || self.brightness.is_some());

        let interval_changed =
            previous.is_some_and(|old| old.refresh_interval_ms != config.refresh_interval_ms);
        if self.panel_visible {
            let fast = Duration::from_millis(config.refresh_interval_ms);
            for (slider, changed) in [
                (&self.volume, volume_changed),
                (&self.brightness, brightness_changed),
            ] {
                if let Some(slider) = slider {
                    // Watch-only sliders still need a first value before the first event
                    if changed {
                        slider.sync_watch(Some(&self.event_tx));
                    }
                    if changed || (interval_changed && !fast.is_zero()) {
                        slider.refresh(fast, true);
                    }
                }
            }
        }
        volume_changed || brightness_changed || interval_changed
    }

    fn sync_grids(&mut self, previous: Option<&WidgetsConfig>) -> bool {
        let config = &self.config.widgets;
        let sections = &self.panel.sections;
        let toggles_changed = previous.is_none_or(|old| {
            old.toggles != config.toggles
                || old.toggle_layout != config.toggle_layout
                || old.toggle_tooltips != config.toggle_tooltips
        });
        let stats_changed = previous.is_none_or(|old| old.stats != config.stats);
        let cards_changed = previous.is_none_or(|old| old.cards != config.cards);
        if toggles_changed {
            replace_grid(
                &mut self.toggles,
                &sections.toggle_container,
                ToggleGrid::new(config, &self.widget_icon_resolver),
                ToggleGrid::root,
            );
        }
        if stats_changed {
            // The replacement may no longer include a battery reader
            super::widgets::stats::clear_battery_state(&self.panel.root);
            replace_grid(
                &mut self.stats,
                &sections.stat_container,
                StatGrid::new(config, &self.widget_icon_resolver),
                StatGrid::root,
            );
        }
        if cards_changed {
            replace_grid(
                &mut self.cards,
                &sections.card_container,
                CardGrid::new(config, &self.widget_icon_resolver),
                CardGrid::root,
            );
        }
        let Some(old) = previous else {
            // New panels start hidden and sample their widgets on first open
            return false;
        };
        self.sync_grid_layout(old);
        let interval_changed = config.refresh_interval_slow_ms != old.refresh_interval_slow_ms;
        if self.panel_visible {
            if toggles_changed {
                if let Some(grid) = &self.toggles {
                    grid.sync_watch(Some(&self.event_tx));
                    grid.refresh(true);
                    self.last_slow_refresh = Some(Instant::now());
                }
            }
            let slow = Duration::from_millis(config.refresh_interval_slow_ms);
            let resample = interval_changed && !slow.is_zero();
            if let Some(grid) = &self.stats {
                if stats_changed || resample {
                    grid.refresh(slow, true);
                }
            }
            if let Some(grid) = &self.cards {
                if cards_changed || resample {
                    grid.refresh(slow, true);
                }
            }
        }
        toggles_changed || stats_changed || cards_changed || interval_changed
    }

    fn sync_grid_layout(&self, old: &WidgetsConfig) {
        let config = &self.config.widgets;
        // A geometry-only edit must preserve live watches, backoff and displayed values
        for (grid, before, after) in [
            (
                self.toggles.as_ref().map(ToggleGrid::root),
                old.toggle_columns,
                config.toggle_columns,
            ),
            (
                self.stats.as_ref().map(StatGrid::root),
                old.stat_columns,
                config.stat_columns,
            ),
            (
                self.cards.as_ref().map(CardGrid::root),
                old.card_columns,
                config.card_columns,
            ),
        ] {
            if let Some(grid) = grid {
                if before != after || old.grid_spacing != config.grid_spacing {
                    apply_grid_layout(grid, after, config.grid_spacing);
                }
            }
        }
    }
}

fn replace_slider(
    slot: &mut Option<CommandSlider>,
    container: &gtk::Box,
    config: &SliderWidgetConfig,
    class: &str,
    previous: Option<&CommandSlider>,
) {
    if let Some(old) = slot.take() {
        container.remove(&old.root);
    }
    if config.enabled {
        let slider = CommandSlider::new(config.clone(), class);
        container.insert_child_after(&slider.root, previous.map(|widget| &widget.root));
        *slot = Some(slider);
    }
}

fn replace_grid<G>(
    slot: &mut Option<G>,
    container: &gtk::Box,
    next: Option<G>,
    root: fn(&G) -> &gtk::FlowBox,
) {
    // Only detach the old grid, keeping the section heading mounted
    if let Some(old) = slot.take() {
        container.remove(root(&old));
    }
    if let Some(grid) = &next {
        container.append(root(grid));
    }
    container.set_visible(next.is_some());
    *slot = next;
}
