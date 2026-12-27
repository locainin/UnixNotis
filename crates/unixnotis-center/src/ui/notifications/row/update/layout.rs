//! Apply configurable text limits and image position to a recycled card

use gtk::prelude::*;
use unixnotis_core::{PanelImagePlacement, PanelNotificationLayout};

use super::super::state::NotificationRowWidgets;

pub(super) fn apply_notification_layout(
    row: &NotificationRowWidgets,
    layout: PanelNotificationLayout,
) {
    row.text_stack.set_spacing(i32::from(layout.text_spacing));
    row.body_row.set_spacing(i32::from(layout.image_spacing));
    row.summary_label.set_lines(i32::from(layout.title_lines));
    row.body_label.set_lines(i32::from(layout.body_lines));
    let vertical = matches!(
        layout.image_placement,
        PanelImagePlacement::Above | PanelImagePlacement::Below
    );
    row.body_row.set_orientation(if vertical {
        gtk::Orientation::Vertical
    } else {
        gtk::Orientation::Horizontal
    });
    row.thumbnail.set_halign(if vertical {
        gtk::Align::Center
    } else {
        gtk::Align::Fill
    });

    // Keep long labels, reply forms and multiple actions on their own line
    let inline = layout.inline_actions
        && !vertical
        && row.actions_box.first_child().is_some_and(|button| {
            button.next_sibling().is_none()
                && button.measure(gtk::Orientation::Horizontal, -1).1 <= 96
        });
    let (source, destination) = if inline {
        (&row.text_stack, &row.body_row)
    } else {
        (&row.body_row, &row.text_stack)
    };
    if row.actions_box.parent().as_ref() == Some(source.upcast_ref()) {
        source.remove(&row.actions_box);
        destination.append(&row.actions_box);
        row.actions_box.set_valign(if inline {
            gtk::Align::Center
        } else {
            gtk::Align::Fill
        });
    }

    // Reorder existing children so action bindings and image ownership remain intact
    let image_first = matches!(
        layout.image_placement,
        PanelImagePlacement::Left | PanelImagePlacement::Above
    );
    let first = if image_first {
        row.thumbnail.upcast_ref::<gtk::Widget>()
    } else {
        row.text_stack.upcast_ref::<gtk::Widget>()
    };
    if row.body_row.first_child().as_ref() != Some(first) {
        row.body_row.reorder_child_after(first, gtk::Widget::NONE);
    }
}
