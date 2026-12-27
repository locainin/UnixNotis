use gtk::glib::object::Cast;
use gtk::prelude::{ListItemExt, WidgetExt};
use std::rc::Rc;

use super::{bind_row, ensure_row_widgets, get_row_widgets, set_row_widgets, RowWidgets};
use crate::ui::icons::IconResolver;
use crate::ui::notifications::item::{RowData, RowItem, RowKind, RowPresentation};

use crate::ui::notifications::test_support as support;

fn new_gtk_item() -> gtk::ListItem {
    gtk::glib::Object::new::<gtk::ListItem>()
}

fn contains_label_text(root: &gtk::Widget, text: &str) -> bool {
    if root
        .downcast_ref::<gtk::Label>()
        .is_some_and(|label| label.text().as_str() == text)
    {
        return true;
    }

    let mut child = root.first_child();
    while let Some(widget) = child {
        if contains_label_text(&widget, text) {
            return true;
        }
        child = widget.next_sibling();
    }
    false
}

fn find_with_class<T: gtk::prelude::IsA<gtk::Widget>>(
    root: &gtk::Widget,
    class_name: &str,
) -> Option<T> {
    if root.has_css_class(class_name) {
        return root.clone().downcast::<T>().ok();
    }

    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(image) = find_with_class(&widget, class_name) {
            return Some(image);
        }
        child = widget.next_sibling();
    }
    None
}

#[gtk::test]
fn set_and_get_row_widgets_round_trips_cached_bundle() {
    support::init_gtk();
    let (command_tx, event_tx) = support::channels();
    let gtk_item = new_gtk_item();
    let widgets = std::rc::Rc::new(RowWidgets::new(RowKind::Notification, command_tx, event_tx));

    set_row_widgets(&gtk_item, widgets.clone());

    let cached = get_row_widgets(&gtk_item).expect("widgets should be cached");
    assert!(std::rc::Rc::ptr_eq(&cached, &widgets));
    assert!(gtk_item.child().is_some());
}

#[gtk::test]
fn row_widget_cache_keeps_bundle_alive_after_setup_owner_is_dropped() {
    support::init_gtk();
    let (command_tx, event_tx) = support::channels();
    let gtk_item = new_gtk_item();
    let widgets = Rc::new(RowWidgets::new(RowKind::Notification, command_tx, event_tx));
    let weak = Rc::downgrade(&widgets);

    set_row_widgets(&gtk_item, widgets);

    // The factory callback may drop its local Rc immediately after setup
    assert!(weak.upgrade().is_some());
    assert!(get_row_widgets(&gtk_item).is_some());
    drop(gtk_item);
    assert!(
        weak.upgrade().is_none(),
        "destroying the list item must release its row immediately"
    );
}

#[gtk::test]
fn ensure_row_widgets_reuses_same_kind() {
    support::init_gtk();
    let (command_tx, event_tx) = support::channels();
    let gtk_item = new_gtk_item();

    let first = ensure_row_widgets(
        &gtk_item,
        RowKind::Notification,
        command_tx.clone(),
        event_tx.clone(),
    );
    let second = ensure_row_widgets(&gtk_item, RowKind::Notification, command_tx, event_tx);

    assert!(std::rc::Rc::ptr_eq(&first, &second));
}

#[gtk::test]
fn ensure_row_widgets_replaces_different_kind() {
    support::init_gtk();
    let (command_tx, event_tx) = support::channels();
    let gtk_item = new_gtk_item();

    let first = ensure_row_widgets(
        &gtk_item,
        RowKind::Notification,
        command_tx.clone(),
        event_tx.clone(),
    );
    let second = ensure_row_widgets(&gtk_item, RowKind::GroupHeader, command_tx, event_tx);

    assert!(!std::rc::Rc::ptr_eq(&first, &second));
}

#[gtk::test]
fn bind_row_refreshes_notification_widget_and_tracks_item_updates() {
    support::init_gtk();
    let (command_tx, event_tx) = support::channels();
    let widgets = Rc::new(RowWidgets::new(RowKind::Notification, command_tx, event_tx));
    let notification = Rc::new(support::notification(1, "Terminal"));
    let item = RowItem::new(RowData::notification(
        Rc::from("terminal"),
        notification,
        false,
        0,
        false,
        true,
        RowPresentation::default(),
    ));

    bind_row(
        widgets.clone(),
        &item,
        &item.data(),
        Rc::new(IconResolver::new()),
    );

    assert!(contains_label_text(
        &widgets.root.clone().upcast::<gtk::Widget>(),
        "summary 1"
    ));

    let changed = Rc::new(support::notification(2, "Terminal"));
    item.update(RowData::notification(
        Rc::from("terminal"),
        changed,
        false,
        0,
        false,
        true,
        RowPresentation::default(),
    ));

    assert!(contains_label_text(
        &widgets.root.clone().upcast::<gtk::Widget>(),
        "summary 2"
    ));
}

#[gtk::test]
fn unbind_disconnects_row_item_update_handler() {
    support::init_gtk();
    let (command_tx, event_tx) = support::channels();
    let widgets = Rc::new(RowWidgets::new(RowKind::Notification, command_tx, event_tx));
    let notification = Rc::new(support::notification(1, "Terminal"));
    let item = RowItem::new(RowData::notification(
        Rc::from("terminal"),
        notification,
        false,
        0,
        false,
        true,
        RowPresentation::default(),
    ));
    bind_row(
        widgets.clone(),
        &item,
        &item.data(),
        Rc::new(IconResolver::new()),
    );
    assert!(contains_label_text(
        &widgets.root.clone().upcast::<gtk::Widget>(),
        "summary 1"
    ));

    widgets.unbind(&IconResolver::new());
    let changed = Rc::new(support::notification(2, "Terminal"));
    item.update(RowData::notification(
        Rc::from("terminal"),
        changed,
        false,
        0,
        false,
        true,
        RowPresentation::default(),
    ));

    assert!(!contains_label_text(
        &widgets.root.clone().upcast::<gtk::Widget>(),
        "summary 1"
    ));
    assert!(!contains_label_text(
        &widgets.root.clone().upcast::<gtk::Widget>(),
        "summary 2"
    ));
}

#[gtk::test]
fn unbind_clears_group_identity_before_async_work_can_repaint_it() {
    support::init_gtk();
    let (command_tx, event_tx) = support::channels();
    let widgets = Rc::new(RowWidgets::new(RowKind::GroupHeader, command_tx, event_tx));
    let notification = Rc::new(support::notification(1, "Example Application"));
    let item = RowItem::new(RowData::group_header(
        Rc::from("example:application"),
        2,
        false,
        notification,
        Default::default(),
    ));
    let resolver = Rc::new(IconResolver::new());

    bind_row(widgets.clone(), &item, &item.data(), resolver.clone());

    let icon = find_with_class::<gtk::Image>(
        &widgets.root.clone().upcast::<gtk::Widget>(),
        unixnotis_core::hooks::group_row::ICON,
    )
    .expect("group identity icon should exist");
    assert!(icon.get_visible());

    widgets.unbind(&resolver);

    assert!(!icon.get_visible());
    assert!(icon.paintable().is_none());
}

#[gtk::test]
fn dropping_a_binding_without_unbind_releases_the_widget_tree() {
    let (command_tx, event_tx) = support::channels();
    let widgets = Rc::new(RowWidgets::new(RowKind::Notification, command_tx, event_tx));
    let weak = Rc::downgrade(&widgets);
    let item = RowItem::new(RowData::default());
    bind_row(
        widgets.clone(),
        &item,
        &item.data(),
        Rc::new(IconResolver::new()),
    );
    drop(widgets);
    assert!(weak.upgrade().is_none());
}

#[gtk::test]
fn both_row_kinds_apply_spacing_when_recycled() {
    let layout = unixnotis_core::Config::parse("[panel.notification_layout]\nrow_spacing = 3")
        .expect("layout")
        .panel
        .notification_layout;
    for kind in [RowKind::Notification, RowKind::GroupHeader] {
        let (command_tx, event_tx) = support::channels();
        let widgets = RowWidgets::new(kind, command_tx, event_tx);
        let resolver = IconResolver::new();
        let mut data = RowData {
            kind,
            ..Default::default()
        };
        data.presentation.layout = layout;
        widgets.refresh(&data, &resolver);
        assert_eq!(widgets.root.margin_bottom(), 3);
        data.presentation.layout = Default::default();
        widgets.refresh(&data, &resolver);
        assert_eq!(widgets.root.margin_bottom(), 8);
    }
}

#[gtk::test]
fn text_refresh_updates_dismissal_and_popup_status() {
    use gtk::prelude::ButtonExt;
    let (_, event_tx) = support::channels();
    let (command_tx, mut commands) = tokio::sync::mpsc::channel(2);
    let widgets = Rc::new(RowWidgets::new(RowKind::Notification, command_tx, event_tx));
    let item = RowItem::new(RowData::notification(
        Rc::from("terminal"),
        Rc::new(support::notification(1, "Terminal")),
        false,
        0,
        false,
        true,
        RowPresentation::default(),
    ));
    bind_row(
        widgets.clone(),
        &item,
        &item.data(),
        Rc::new(IconResolver::new()),
    );
    let root = widgets.root.upcast_ref::<gtk::Widget>();
    let close =
        find_with_class::<gtk::Button>(root, "unixnotis-panel-close").expect("close button");
    let mut next = item.data();
    let notification = Rc::make_mut(next.notification.as_mut().expect("notification"));
    notification.generation = 99;
    notification.summary = "Replaced".into();
    notification.popup_decision.decided_at_unix_ms = 1;
    notification.popup_decision.admission_at_commit = unixnotis_core::PopupAdmissionView::Dnd;
    let expected = notification.key();
    item.update(next);
    assert!(contains_label_text(root, "Replaced"));
    assert!(contains_label_text(
        root,
        "Popup not shown — Do Not Disturb was enabled"
    ));
    close.emit_clicked();
    assert!(
        matches!(commands.try_recv(), Ok(crate::control::UiCommand::Dismiss(key)) if key == expected)
    );
}
