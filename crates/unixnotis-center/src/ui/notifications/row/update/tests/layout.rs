//! Recycled notification layout behavior

use super::super::super::test_support::{
    notification_row, row_data, sample_notification, RowFlags,
};
use super::update_notification_row;
use crate::ui::icons::IconResolver;
use gtk::prelude::*;
use std::rc::Rc;

#[gtk::test]
fn notification_layout_reorders_images_and_resets_recycled_text_limits() {
    let (_root, row) = notification_row();
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(2);
    let resolver = IconResolver::new();
    let mut data = row_data(Rc::new(sample_notification()), RowFlags::default());
    data.presentation.layout = unixnotis_core::Config::parse(
        "[panel.notification_layout]\ntext_spacing = 7\nimage_spacing = 10",
    )
    .expect("custom gaps")
    .panel
    .notification_layout;
    data.presentation.layout.title_lines = 3;
    data.presentation.layout.body_lines = 8;
    for (placement, orientation, image_first) in [
        (
            unixnotis_core::PanelImagePlacement::Right,
            gtk::Orientation::Horizontal,
            false,
        ),
        (
            unixnotis_core::PanelImagePlacement::Above,
            gtk::Orientation::Vertical,
            true,
        ),
        (
            unixnotis_core::PanelImagePlacement::Below,
            gtk::Orientation::Vertical,
            false,
        ),
        (
            unixnotis_core::PanelImagePlacement::Left,
            gtk::Orientation::Horizontal,
            true,
        ),
    ] {
        data.presentation.layout.image_placement = placement;
        update_notification_row(&row, &data, &resolver, &command_tx);
        assert_eq!(row.body_row.orientation(), orientation);
        assert_eq!(row.body_row.spacing(), 10);
        assert_eq!(row.text_stack.spacing(), 7);
        assert_eq!(
            row.body_row.first_child().as_ref() == Some(row.thumbnail.upcast_ref()),
            image_first
        );
        assert_eq!(row.summary_label.lines(), 3);
        assert_eq!(row.body_label.lines(), 8);
        assert_eq!(
            row.body_row.observe_children().n_items(),
            2,
            "reordering must not duplicate widgets"
        );
    }
    data.presentation.layout = unixnotis_core::PanelNotificationLayout::default();
    update_notification_row(&row, &data, &resolver, &command_tx);
    assert_eq!(row.body_row.spacing(), 8);
    assert_eq!(row.text_stack.spacing(), 2);
    assert_eq!(row.summary_label.lines(), 2);
    assert_eq!(row.body_label.lines(), 5);
}

#[gtk::test]
fn compact_actions_restore_stack_for_multiple_buttons() {
    let (_root, row) = notification_row();
    let layout = unixnotis_core::PanelNotificationLayout {
        inline_actions: true,
        ..Default::default()
    };
    row.actions_box.append(&gtk::Button::with_label("Open"));
    super::super::layout::apply_notification_layout(&row, layout);
    assert_eq!(
        row.actions_box.parent(),
        Some(row.body_row.clone().upcast())
    );
    row.actions_box.append(&gtk::Button::with_label("Reply"));
    super::super::layout::apply_notification_layout(&row, layout);
    assert_eq!(row.actions_box.parent(), Some(row.text_stack.upcast()));
}

#[gtk::test]
fn replacements_remeasure_only_the_visible_body() {
    let (root, row) = notification_row();
    let (tx, _rx) = tokio::sync::mpsc::channel(2);
    let resolver = IconResolver::new();
    let height = |generation, body: &str| {
        let mut snapshot = sample_notification();
        snapshot.generation = generation;
        snapshot.body = body.to_owned();
        let data = row_data(
            Rc::new(snapshot),
            RowFlags {
                is_active: true,
                ..Default::default()
            },
        );
        update_notification_row(&row, &data, &resolver, &tx);
        root.measure(gtk::Orientation::Vertical, 320).1
    };
    let initial = height(1, "");
    let expanded = height(2, "first\nsecond\nthird");
    let compact = height(3, "final");
    assert!(
        initial < compact && compact < expanded,
        "{initial} < {compact} < {expanded}"
    );
    assert_eq!(height(4, ""), initial);
}
