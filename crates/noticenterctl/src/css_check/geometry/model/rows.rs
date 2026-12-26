//! Minimum widths for the homogeneous GTK grids used by custom widget rows

use unixnotis_core::{Config, PanelWidgetSection as Section, WidgetCell, WidgetTarget as Target};

use super::{fixed_grid::Grid, GeometryModel};

impl GeometryModel {
    pub(super) fn row_width(
        &self,
        config: &Config,
        cells: &[WidgetCell],
        placed: &mut Vec<Target>,
    ) -> Option<i64> {
        let gap = i64::from(config.widgets.grid_spacing);
        let mut columns = 0;
        let mut column_width = 0;
        for cell in cells {
            let width = match cell {
                WidgetCell::Group { rows, .. } => rows
                    .iter()
                    .filter_map(|row| self.row_width(config, row, placed))
                    .max()
                    .map(|width| self.layout_group.enclosing_width_px(width)),
                WidgetCell::Name(name) | WidgetCell::Spanned { widget: name, .. } => {
                    let target = config.widgets.widget_target(name).ok()?;
                    placed.push(target);
                    self.cell_width(config, target)
                }
            };
            // Empty sections have no visible GTK child and reserve no columns
            let Some(width) = width else { continue };
            let span = i64::from(cell.span());
            // The gaps inside a span count towards the width available to that widget
            let content = (width - (span - 1) * gap).max(0);
            column_width = column_width.max((content + span - 1) / span);
            columns += span;
        }
        if columns == 0 {
            return None;
        }
        let width = columns * column_width + (columns - 1) * gap;
        Some(self.layout_row.enclosing_width_px(width))
    }

    fn cell_width(&self, config: &Config, target: Target) -> Option<i64> {
        match target {
            Target::Toggle(_) => Some(Grid::Toggles.item_width(self)),
            Target::Stat(_) => Some(Grid::Stats.item_width(self)),
            Target::Card(_) => Some(Grid::Cards.item_width(self)),
            Target::Section(Section::Toggles) => Grid::Toggles.section_width(self, config),
            Target::Section(Section::Stats) => Grid::Stats.section_width(self, config),
            Target::Section(Section::Cards) => Grid::Cards.section_width(self, config),
            Target::Section(Section::Media) => config
                .media
                .enabled
                .then(|| self.media_minimum_panel_width_px(config) - self.panel.inner_insets_px()),
            Target::Volume | Target::Brightness | Target::Section(Section::Sliders) => {
                (config.widgets.volume.enabled || config.widgets.brightness.enabled)
                    .then(|| self.slider.outer_width_px(0))
            }
        }
    }

    pub(super) fn has_remaining_slider(config: &Config, placed: &[Target]) -> bool {
        !placed.contains(&Target::Section(Section::Sliders))
            && ((config.widgets.volume.enabled && !placed.contains(&Target::Volume))
                || (config.widgets.brightness.enabled && !placed.contains(&Target::Brightness)))
    }
}
