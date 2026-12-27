//! Build panel sections on startup and after config reloads

use gtk::prelude::*;

use unixnotis_core::{css::hooks, Config, IconAssetResolver};

use super::panel::widgets::PanelWidgets;
use super::widgets::{
    brightness::BrightnessWidget, cards::CardGrid, stats::StatGrid, toggles::ToggleGrid,
    volume::VolumeWidget,
};

pub(super) fn build_quick_controls(
    panel: &PanelWidgets,
    config: &Config,
) -> (Option<VolumeWidget>, Option<BrightnessWidget>) {
    let controls = &panel.sections.quick_controls;
    let volume = config.widgets.volume.enabled.then(|| {
        let widget = VolumeWidget::new(config.widgets.volume.clone());
        controls.append(widget.root());
        widget
    });
    let brightness = config.widgets.brightness.enabled.then(|| {
        let widget = BrightnessWidget::new(config.widgets.brightness.clone());
        controls.append(widget.root());
        widget
    });
    controls.set_visible(volume.is_some() || brightness.is_some());
    (volume, brightness)
}

pub(super) fn build_extra_widgets(
    panel: &PanelWidgets,
    config: &Config,
    icon_resolver: &IconAssetResolver,
) -> (Option<ToggleGrid>, Option<StatGrid>, Option<CardGrid>) {
    let toggles = ToggleGrid::new(&config.widgets, icon_resolver);
    let stats = StatGrid::new(&config.widgets, icon_resolver);
    let cards = CardGrid::new(&config.widgets, icon_resolver);

    // Hide the entire section, including its heading, when every entry is disabled
    let sections = &panel.sections;
    for (container, grid) in [
        (
            &sections.toggle_container,
            toggles.as_ref().map(ToggleGrid::root),
        ),
        (&sections.stat_container, stats.as_ref().map(StatGrid::root)),
        (&sections.card_container, cards.as_ref().map(CardGrid::root)),
    ] {
        container.set_visible(grid.is_some());
        if let Some(grid) = grid {
            container.append(grid);
        }
    }
    (toggles, stats, cards)
}

pub(super) fn clear_container(container: &gtk::Box) {
    // Clear children before repopulating to avoid duplicates on reload
    while let Some(child) = container.last_child() {
        if child.has_css_class(hooks::panel_shell::SECTION_HEADER) {
            break;
        }
        container.remove(&child);
    }
}
