//! Widget handles owned by the panel header

use super::actions::PanelActionWidgets;
use super::search::PanelSearchWidgets;

pub(in crate::ui) struct PanelHeaderWidgets {
    pub(in crate::ui) activity: super::activity::Activity,
    // Structural handles remain grouped so callers do not rebuild child relationships
    pub(in crate::ui) root: gtk::Box,
    pub(in crate::ui) top: gtk::Box,
    pub(super) spacer: gtk::Box,
    pub(in crate::ui) action_row: gtk::Box,
    pub(in crate::ui) title: gtk::Label,
    pub(in crate::ui) subtitle: gtk::Label,
    pub(in crate::ui) count: gtk::Label,
    // Feature groups own their internal controls and signal state
    pub(in crate::ui) search: PanelSearchWidgets,
    pub(in crate::ui) actions: PanelActionWidgets,
}

impl PanelHeaderWidgets {
    pub(in crate::ui) fn place_actions(&self, config: &unixnotis_core::PanelConfig) {
        use gtk::prelude::*;
        // Preserve the second line on narrow panels and for text controls
        let compact = config.activity_strip
            && config.width >= 480
            && [
                &config.focus_action,
                &config.dnd_action,
                &config.search_action,
                &config.clear_action,
                &config.close_action,
            ]
            .iter()
            .all(|a| a.icon_only);
        let (source, target) = if compact {
            (&self.root, &self.top)
        } else {
            (&self.top, &self.root)
        };
        if self.action_row.parent().as_ref() == Some(source.upcast_ref()) {
            source.remove(&self.action_row);
            if compact {
                target.insert_child_after(&self.action_row, Some(&self.spacer));
            } else {
                target.insert_child_after(&self.action_row, Some(&self.top));
            }
        }
    }
}
