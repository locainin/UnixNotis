//! Panel-local motion preference policy

use gtk::prelude::*;
use unixnotis_core::css::hooks;

use super::notice::RELOAD_NOTICE_TRANSITION_MS;
use super::widgets::PanelWidgets;
use crate::ui::motion::apply_revealer_preference;

pub(in crate::ui) fn apply_motion(panel: &PanelWidgets, config: &unixnotis_core::PanelConfig) {
    apply_motion_class(&panel.root, config.reduced_motion);
    for revealer in [
        &panel.sections.widget_revealer,
        &panel.header.search.revealer,
    ] {
        apply_revealer_preference(revealer, config.reveal_duration_ms, config.reduced_motion);
    }
    for notice in [&panel.reload_notice.revealer, &panel.action_notice.revealer] {
        apply_revealer_preference(notice, RELOAD_NOTICE_TRANSITION_MS, config.reduced_motion);
    }
}

fn apply_motion_class(root: &gtk::Box, reduced_motion: bool) {
    if reduced_motion {
        // One stable class lets the internal policy layer cover custom and stock themes
        root.add_css_class(hooks::panel_shell::REDUCED_MOTION);
    } else {
        root.remove_css_class(hooks::panel_shell::REDUCED_MOTION);
    }
}

#[cfg(test)]
#[path = "tests/motion.rs"]
mod tests;
