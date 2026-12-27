//! Collected geometry state and final panel budget warnings

use unixnotis_core::Config;

use super::box_metrics::BoxMetrics;
use super::constants::WIDTH_WARNING_TOLERANCE_PX;
use super::fixed_grid::Grid;

#[derive(Default)]
pub(in crate::css_check) struct GeometryModel {
    // Panel chrome is the first width budget every child must fit inside
    pub(super) panel: BoxMetrics,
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
        // Keep warnings in panel order, independent of stylesheet rule order
        [
            Grid::Toggles.warning(self, config),
            Grid::Stats.warning(self, config),
            Grid::Cards.warning(self, config),
            self.media_width_warning(config),
            self.media_height_warning(config),
            self.media_art_target_warning(),
        ]
        .into_iter()
        .flatten()
        .collect()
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
