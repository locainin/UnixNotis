//! Collected geometry state and final panel budget warnings

use unixnotis_core::{Config, PanelWidgetSection, WidgetTarget};

use super::box_metrics::BoxMetrics;
use super::constants::WIDTH_WARNING_TOLERANCE_PX;
use super::fixed_grid::Grid;

#[derive(Default)]
pub(in crate::css_check) struct GeometryModel {
    // Panel chrome is the first width budget every child must fit inside
    pub(super) panel: BoxMetrics,
    pub(super) layout_row: BoxMetrics,
    pub(super) layout_group: BoxMetrics,
    pub(super) slider: BoxMetrics,
    // Toggle widths are tracked as section, grid, and item layers
    pub(super) toggle_section: BoxMetrics,
    pub(super) toggle_grid: BoxMetrics,
    pub(super) toggle_item: BoxMetrics,
    // Stat widths follow the same pattern with a different grid size
    pub(super) stat_section: BoxMetrics,
    pub(super) stat_grid: BoxMetrics,
    pub(super) stat_item: BoxMetrics,
    // Info cards share the fixed-grid math too
    pub(super) card_section: BoxMetrics,
    pub(super) card_grid: BoxMetrics,
    pub(super) card_item: BoxMetrics,
    // Media carries more moving parts, so each width-owning node is tracked on its own
    pub(super) media_container: BoxMetrics,
    pub(super) media_stack: BoxMetrics,
    pub(super) media_row: BoxMetrics,
    pub(super) media_header: BoxMetrics,
    pub(super) media_body: BoxMetrics,
    pub(super) media_text: BoxMetrics,
    pub(super) media_main: BoxMetrics,
    pub(super) media_meta: BoxMetrics,
    pub(super) media_nav: BoxMetrics,
    pub(super) media_nav_strip: BoxMetrics,
    pub(super) media_card: BoxMetrics,
    pub(super) media_art: BoxMetrics,
    pub(super) media_art_frame: BoxMetrics,
    pub(super) media_control_strip: BoxMetrics,
    pub(super) media_action_rail: BoxMetrics,
    pub(super) media_controls: BoxMetrics,
    pub(super) media_button: BoxMetrics,
    // Text rows can have different minimum heights in the same media card
    pub(super) media_source: BoxMetrics,
    pub(super) media_position: BoxMetrics,
    pub(super) media_title: BoxMetrics,
    pub(super) media_artist: BoxMetrics,
}

impl GeometryModel {
    pub(in crate::css_check) fn finalize_warnings(&self, config: &Config) -> Vec<String> {
        let mut warnings = Vec::new();
        let mut placed = Vec::new();
        for (index, cells) in config.widgets.rows.iter().enumerate() {
            let Some(width) = self.row_width(config, cells, &mut placed) else {
                continue;
            };
            if let Some(warning) = width_warning(
                &format!("widget row {}", index + 1),
                width + self.panel.inner_insets_px(),
                config.panel.width,
                "adjust column spans, gaps or widget minimum widths",
            ) {
                warnings.push(warning);
            }
        }
        // A moved control no longer consumes space in its original grid
        for grid in [Grid::Toggles, Grid::Stats, Grid::Cards] {
            warnings.extend(grid.warning(self, config, &placed));
        }
        if !placed.contains(&WidgetTarget::Section(PanelWidgetSection::Media)) {
            warnings.extend(self.media_width_warning(config));
        }
        if Self::has_remaining_slider(config, &placed) {
            warnings.extend(width_warning(
                "slider",
                self.slider.outer_width_px(0) + self.panel.inner_insets_px(),
                config.panel.width,
                "reduce the slider minimum width or its horizontal insets",
            ));
        }
        warnings.extend(self.media_height_warning(config));
        warnings.extend(self.media_art_target_warning());
        warnings
    }
}

pub(in crate::css_check::geometry) fn width_warning(
    label: &str,
    required_panel_width_px: i64,
    panel_width_px: i32,
    natural_width_note: &str,
) -> Option<String> {
    // Small rounding drift should not become a warning
    if required_panel_width_px <= i64::from(panel_width_px) + WIDTH_WARNING_TOLERANCE_PX {
        return None;
    }

    // The message keeps both numbers visible so a theme author can see whether the issue is
    // a tiny overshoot or a layout that is far outside the configured panel budget
    Some(format!(
        "{label} looks like it needs about {required_panel_width_px}px of panel width, but [panel].width={panel_width_px}; {natural_width_note}"
    ))
}
