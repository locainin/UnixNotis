//! Statistic card hooks and panel power state

use gtk::prelude::*;
use unixnotis_core::css::hooks::panel_shell;

use super::builtin::BatteryState;
use crate::ui::panel::set_class_state;

pub(in crate::ui) fn clear_battery_state(panel: &gtk::Box) {
    sync_battery_classes(panel.upcast_ref(), BatteryState::Neutral);
}

pub(super) fn apply_battery_state(card: &gtk::Box, state: BatteryState) -> bool {
    // Resolve at delivery so detached cards cannot restyle a replacement grid
    let Some(panel) = std::iter::successors(card.parent(), WidgetExt::parent)
        .find(|widget| widget.has_css_class(panel_shell::ROOT))
    else {
        return false;
    };
    sync_battery_classes(&panel, state)
}

fn sync_battery_classes(panel: &gtk::Widget, state: BatteryState) -> bool {
    let charging = set_class_state(
        panel,
        panel_shell::CHARGING,
        state == BatteryState::Charging,
    );
    let discharging = set_class_state(
        panel,
        panel_shell::ON_BATTERY,
        state == BatteryState::Discharging,
    );
    charging || discharging
}

pub(super) fn stat_kind_css_class(kind: &str) -> Option<String> {
    super::super::kind_css::widget_kind_css_class("unixnotis-stat-kind-", kind)
}

#[cfg(test)]
#[path = "tests/style.rs"]
mod tests;
