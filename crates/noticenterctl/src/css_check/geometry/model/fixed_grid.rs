//! Compare a grid with the same layout in the stock theme

use unixnotis_core::{Config, PanelWidgetSection, WidgetTarget};

use super::constants::{
    CARD_FALLBACK_CONTENT_WIDTH_PX, STAT_FALLBACK_CONTENT_WIDTH_PX,
    TOGGLE_FALLBACK_CONTENT_WIDTH_PX,
};
use super::{stock_config, stock_geometry_model, width_warning, GeometryModel};

#[derive(Clone, Copy)]
pub(super) enum Grid {
    Toggles,
    Stats,
    Cards,
}

struct Measurement {
    configured: usize,
    occupied: usize,
    width: i64,
}

impl Grid {
    pub(super) fn warning(
        self,
        model: &GeometryModel,
        config: &Config,
        placed: &[WidgetTarget],
    ) -> Option<String> {
        let (section, label) = match self {
            Self::Toggles => (PanelWidgetSection::Toggles, "toggle grid"),
            Self::Stats => (PanelWidgetSection::Stats, "stat grid"),
            Self::Cards => (PanelWidgetSection::Cards, "card grid"),
        };
        if placed.contains(&WidgetTarget::Section(section)) {
            return None;
        }
        let moved = placed
            .iter()
            .filter(|target| target.section() == section)
            .count();
        let current = self.measure(model, config, moved);
        if current.occupied == 0 {
            return None;
        }
        let stock = self.measure(stock_geometry_model(), stock_config(), 0);
        // Default column counts use the stock panel as the baseline for theme overrides
        // A different grid shape needs its own absolute minimum width
        let required =
            if current.configured == stock.configured && current.occupied == stock.occupied {
                i64::from(stock_config().panel.width) + current.width - stock.width
            } else {
                current.width
            };
        width_warning(
            label,
            required,
            config.panel.width,
            "GTK natural width can still widen the panel when fixed columns ask for more room",
        )
    }

    pub(super) fn section_width(self, model: &GeometryModel, config: &Config) -> Option<i64> {
        let section = self.measure(model, config, 0);
        (section.occupied > 0).then_some(section.width - model.panel.inner_insets_px())
    }

    pub(super) fn item_width(self, model: &GeometryModel) -> i64 {
        match self {
            Self::Toggles => model
                .toggle_item
                .outer_width_px(TOGGLE_FALLBACK_CONTENT_WIDTH_PX),
            Self::Stats => model
                .stat_item
                .outer_width_px(STAT_FALLBACK_CONTENT_WIDTH_PX),
            Self::Cards => model
                .card_item
                .outer_width_px(CARD_FALLBACK_CONTENT_WIDTH_PX),
        }
    }

    fn measure(self, model: &GeometryModel, config: &Config, moved: usize) -> Measurement {
        let widgets = &config.widgets;
        let (configured, enabled, section, grid) = match self {
            Self::Toggles => (
                widgets.toggle_columns,
                widgets.toggles.iter().filter(|w| w.enabled).count(),
                &model.toggle_section,
                &model.toggle_grid,
            ),
            Self::Stats => (
                widgets.stat_columns,
                widgets.stats.iter().filter(|w| w.enabled).count(),
                &model.stat_section,
                &model.stat_grid,
            ),
            Self::Cards => (
                widgets.card_columns,
                widgets.cards.iter().filter(|w| w.enabled).count(),
                &model.card_section,
                &model.card_grid,
            ),
        };
        // Only enabled cells occupy columns, and only adjacent cells need a gap
        let occupied = configured.min(enabled.saturating_sub(moved));
        let columns = i64::try_from(occupied).expect("grid columns are bounded by config");
        let width = model.panel.inner_insets_px()
            + section.outer_insets_px()
            + grid.outer_insets_px()
            + columns * self.item_width(model)
            + (columns - 1).max(0) * i64::from(widgets.grid_spacing);
        Measurement {
            configured,
            occupied,
            width,
        }
    }
}
