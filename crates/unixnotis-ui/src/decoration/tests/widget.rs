use gtk::prelude::*;
use unixnotis_core::{CutCorners, NotificationDecorationConfig};

use crate::{CutCorner, NotificationDecoration};

fn child_at(root: &gtk::Box, index: usize) -> gtk::Widget {
    root.observe_children()
        .item(u32::try_from(index).expect("small child index"))
        .and_downcast::<gtk::Widget>()
        .expect("decoration slot child")
}

#[gtk::test]
fn decoration_reserves_bounded_top_and_bottom_space_without_targeting_slots() {
    let card = gtk::Label::new(Some("notification"));
    let decoration = NotificationDecoration::new(
        &card,
        NotificationDecorationConfig {
            top_height: 24,
            bottom_height: 18,
        },
    );
    let root = decoration.widget();
    let top = child_at(root, 0);
    let content = child_at(root, 1);
    let bottom = child_at(root, 2);

    assert_eq!(content, card.upcast_ref::<gtk::Widget>().clone());
    assert_eq!(top.height_request(), 24);
    assert_eq!(bottom.height_request(), 18);
    assert!(top.is_visible());
    assert!(bottom.is_visible());
    assert!(!top.can_target());
    assert!(!bottom.can_target());
    assert!(!top.is_focusable());
    assert!(!bottom.is_focusable());
    assert_eq!(top.accessible_role(), gtk::AccessibleRole::Presentation);
    assert_eq!(bottom.accessible_role(), gtk::AccessibleRole::Presentation);
    assert!(top.has_css_class("unixnotis-notification-decoration-top"));
    assert!(bottom.has_css_class("unixnotis-notification-decoration-bottom"));
}

#[gtk::test]
fn decoration_updates_recycled_rows_and_preserves_content_child() {
    let card = gtk::Label::new(Some("reused row"));
    let decoration = NotificationDecoration::new(
        &card,
        NotificationDecorationConfig {
            top_height: 32,
            bottom_height: 12,
        },
    );
    let root = decoration.widget().clone();
    let top = child_at(&root, 0);
    let content = child_at(&root, 1);
    let bottom = child_at(&root, 2);

    decoration.set_config(NotificationDecorationConfig::default());

    assert_eq!(child_at(&root, 1), content);
    assert_eq!(top.height_request(), 0);
    assert_eq!(bottom.height_request(), 0);
    assert!(!top.is_visible());
    assert!(!bottom.is_visible());
    assert_eq!(
        card.parent().as_ref(),
        Some(root.upcast_ref::<gtk::Widget>())
    );
}

#[gtk::test]
fn decoration_measurement_includes_both_slots_without_clipping_the_card() {
    let card = gtk::Label::new(Some("measured notification"));
    let decoration = NotificationDecoration::new(
        &card,
        NotificationDecorationConfig {
            top_height: 16,
            bottom_height: 20,
        },
    );
    let root = decoration.widget();

    let (_, card_height, _, _) = card.measure(gtk::Orientation::Vertical, -1);
    let (_, root_height, _, _) = root.measure(gtk::Orientation::Vertical, -1);

    assert_eq!(root_height, card_height + 16 + 20);
}

#[gtk::test]
fn decoration_keeps_cut_corner_card_clipping_local_to_the_card() {
    let card = gtk::Label::new(Some("clipped card"));
    let clipped = CutCorner::new(
        &card,
        CutCorners {
            top_left: 12,
            ..CutCorners::default()
        },
    );
    let decoration = NotificationDecoration::new(
        &clipped,
        NotificationDecorationConfig {
            top_height: 20,
            bottom_height: 20,
        },
    );
    let root = decoration.widget();

    assert_eq!(
        clipped.parent().as_ref(),
        Some(root.upcast_ref::<gtk::Widget>())
    );
    assert_eq!(
        card.parent().as_ref(),
        Some(clipped.upcast_ref::<gtk::Widget>())
    );
    assert!(child_at(root, 0).is_visible());
    assert!(child_at(root, 2).is_visible());
}
