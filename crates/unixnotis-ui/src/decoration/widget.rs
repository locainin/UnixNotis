//! GTK wrapper that reserves non-interactive decoration slots around one child

use gtk::prelude::*;
use unixnotis_core::{css::hooks, NotificationDecorationConfig};

/// Vertical wrapper for CSS-owned decoration space and one interactive card child
pub struct NotificationDecoration {
    root: gtk::Box,
    top: gtk::Box,
    bottom: gtk::Box,
}

impl NotificationDecoration {
    /// Build a wrapper around an existing card without changing the card's widget type
    #[must_use]
    pub fn new(child: &impl IsA<gtk::Widget>, config: NotificationDecorationConfig) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class(hooks::notification_decoration::ROOT);
        root.set_hexpand(true);
        root.set_vexpand(false);

        let top = decoration_slot(hooks::notification_decoration::TOP);
        let bottom = decoration_slot(hooks::notification_decoration::BOTTOM);
        root.append(&top);
        root.append(child);
        root.append(&bottom);

        let decoration = Self { root, top, bottom };
        decoration.set_config(config);
        decoration
    }

    /// Return the wrapper widget to append to a panel or popup parent
    #[must_use]
    pub const fn widget(&self) -> &gtk::Box {
        &self.root
    }

    /// Update slot geometry while retaining the existing child and CSS state
    pub fn set_config(&self, config: NotificationDecorationConfig) {
        set_slot_height(&self.top, config.top_height);
        set_slot_height(&self.bottom, config.bottom_height);
    }
}

fn decoration_slot(class_name: &str) -> gtk::Box {
    let slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    slot.add_css_class(class_name);
    slot.set_hexpand(true);
    slot.set_vexpand(false);
    slot.set_halign(gtk::Align::Fill);
    slot.set_valign(gtk::Align::Fill);
    slot.set_can_target(false);
    slot.set_focusable(false);
    slot.set_accessible_role(gtk::AccessibleRole::Presentation);
    slot
}

fn set_slot_height(slot: &gtk::Box, height: u16) {
    let height = i32::from(height);
    slot.set_height_request(height);
    slot.set_visible(height > 0);
}
