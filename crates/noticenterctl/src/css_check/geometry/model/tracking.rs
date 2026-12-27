use super::{BoxMetrics, GeometryModel};

impl GeometryModel {
    pub(in super::super) fn target_mut(&mut self, class_name: &str) -> Option<&mut BoxMetrics> {
        // Layout and button aliases refer to the same widget on both axes
        Some(match class_name {
            ".unixnotis-panel" => &mut self.panel,
            ".unixnotis-layout-row" => &mut self.layout_row,
            ".unixnotis-layout-group" => &mut self.layout_group,
            ".unixnotis-quick-slider" => &mut self.slider,
            ".unixnotis-toggle-section" => &mut self.toggle_section,
            ".unixnotis-toggle-grid" => &mut self.toggle_grid,
            ".unixnotis-toggle" => &mut self.toggle_item,
            ".unixnotis-stat-section" => &mut self.stat_section,
            ".unixnotis-stat-grid" => &mut self.stat_grid,
            ".unixnotis-stat-card" => &mut self.stat_item,
            ".unixnotis-card-section" => &mut self.card_section,
            ".unixnotis-card-grid" => &mut self.card_grid,
            ".unixnotis-info-card" => &mut self.card_item,
            ".unixnotis-media-container" => &mut self.media_container,
            ".unixnotis-media-stack"
            | ".unixnotis-media-stack-carousel"
            | ".unixnotis-media-stack-inline"
            | ".unixnotis-media-stack-stacked"
            | ".unixnotis-media-stack-showcase"
            | ".unixnotis-media-stack-player" => &mut self.media_stack,
            ".unixnotis-media-row"
            | ".unixnotis-media-row-carousel"
            | ".unixnotis-media-row-inline"
            | ".unixnotis-media-row-stacked"
            | ".unixnotis-media-row-showcase"
            | ".unixnotis-media-row-player" => &mut self.media_row,
            ".unixnotis-media-header" => &mut self.media_header,
            ".unixnotis-media-body" => &mut self.media_body,
            ".unixnotis-media-text" => &mut self.media_text,
            ".unixnotis-media-main" => &mut self.media_main,
            ".unixnotis-media-meta" => &mut self.media_meta,
            ".unixnotis-media-nav" | ".unixnotis-media-nav-prev" | ".unixnotis-media-nav-next" => {
                &mut self.media_nav
            }
            ".unixnotis-media-nav-strip" => &mut self.media_nav_strip,
            ".unixnotis-media-card"
            | ".unixnotis-media-card-carousel"
            | ".unixnotis-media-card-inline"
            | ".unixnotis-media-card-stacked"
            | ".unixnotis-media-card-showcase"
            | ".unixnotis-media-card-player" => &mut self.media_card,
            ".unixnotis-media-art" => &mut self.media_art,
            ".unixnotis-media-art-frame" => &mut self.media_art_frame,
            ".unixnotis-media-control-strip" => &mut self.media_control_strip,
            ".unixnotis-media-action-rail" => &mut self.media_action_rail,
            ".unixnotis-media-controls" => &mut self.media_controls,
            ".unixnotis-media-button"
            | ".unixnotis-media-button-prev"
            | ".unixnotis-media-button-play"
            | ".unixnotis-media-button-next" => &mut self.media_button,
            ".unixnotis-media-source" => &mut self.media_source,
            ".unixnotis-media-position" => &mut self.media_position,
            ".unixnotis-media-title" => &mut self.media_title,
            ".unixnotis-media-artist" => &mut self.media_artist,
            _ => return None,
        })
    }
}
