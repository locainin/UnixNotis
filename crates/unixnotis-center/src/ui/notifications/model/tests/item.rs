use std::cell::Cell;
use std::rc::Rc;

use gtk::glib::object::ObjectExt;
use unixnotis_core::{NotificationImage, NotificationView};

use super::{RowData, RowItem, RowKind, RowPresentation};

fn notification(id: u32) -> Rc<NotificationView> {
    Rc::new(NotificationView {
        id,
        generation: u64::from(id),
        app_name: "Terminal".to_string(),
        attribution: unixnotis_core::NotificationAttribution::default(),
        summary: "summary".to_string(),
        body: "body".to_string(),
        actions: Vec::new(),
        inline_reply: unixnotis_core::InlineReply::default(),
        inline_reply_policy: unixnotis_core::InlineReplyPolicy::Allow,
        urgency: 1,
        category: String::new(),
        is_transient: false,
        received_at_unix_seconds: 0,
        image: NotificationImage::default(),
        card: unixnotis_core::NotificationCard::default(),
        popup_decision: unixnotis_core::PopupDecisionRecord::default(),
        popup_hide_after_ms: 0,
    })
}

#[test]
fn row_data_group_header_sets_expected_fields() {
    let sample = notification(7);
    let data = RowData::group_header(
        Rc::from("terminal"),
        4,
        true,
        sample.clone(),
        Default::default(),
    );

    assert_eq!(data.kind, RowKind::GroupHeader);
    assert_eq!(data.count, 4);
    assert!(data.expanded);
    assert!(Rc::ptr_eq(
        data.notification.as_ref().expect("sample"),
        &sample
    ));
}

#[test]
fn row_data_notification_sets_expected_fields() {
    let view = notification(42);
    let presentation = RowPresentation {
        received_at_ms: 123,
        show_metadata: true,
        show_thumbnail: true,
        ..RowPresentation::default()
    };

    let data = RowData::notification(
        Rc::from("terminal"),
        view.clone(),
        true,
        2,
        false,
        true,
        presentation.clone(),
    );

    assert_eq!(data.kind, RowKind::Notification);
    assert_eq!(data.id, 42);
    assert!(data.collapsed_group_preview);
    assert_eq!(data.stack_depth, 2);
    assert!(data.is_active);
    assert_eq!(data.presentation, presentation);
    assert!(Rc::ptr_eq(data.notification.as_ref().expect("view"), &view));
}

#[test]
fn row_item_update_emits_only_for_changed_data() {
    let item = RowItem::new(RowData::notification(
        Rc::from("terminal"),
        notification(1),
        false,
        0,
        false,
        true,
        RowPresentation::default(),
    ));
    let updates = Rc::new(Cell::new(0));
    let updates_clone = updates.clone();
    item.connect_local("updated", false, move |_| {
        updates_clone.set(updates_clone.get() + 1);
        None
    });

    let same = item.data();
    item.update(same);
    assert_eq!(updates.get(), 0);

    item.update(RowData::notification(
        Rc::from("terminal"),
        notification(2),
        false,
        0,
        false,
        true,
        RowPresentation::default(),
    ));
    assert_eq!(updates.get(), 1);
}

#[test]
fn row_data_equivalence_requires_every_rendered_field_to_match() {
    let group = Rc::<str>::from("terminal");
    let view = notification(1);
    let base = RowData::notification(
        group.clone(),
        view.clone(),
        false,
        0,
        false,
        true,
        RowPresentation {
            received_at_ms: 12,
            show_metadata: true,
            show_thumbnail: false,
            ..RowPresentation::default()
        },
    );

    assert!(base.is_equivalent(&base.clone()));

    let mut changed = base.clone();
    changed.kind = RowKind::GroupHeader;
    assert!(!base.is_equivalent(&changed));

    let mut changed = base.clone();
    changed.id = 2;
    assert!(!base.is_equivalent(&changed));

    let mut changed = base.clone();
    changed.group_key = Rc::from("browser");
    assert!(!base.is_equivalent(&changed));

    let mut changed = base.clone();
    changed.count = 4;
    assert!(!base.is_equivalent(&changed));

    let mut changed = base.clone();
    changed.expanded = true;
    assert!(!base.is_equivalent(&changed));

    let mut changed = base.clone();
    changed.presentation.layout.grouping = unixnotis_core::NotificationGrouping::Flat;
    assert!(!base.is_equivalent(&changed));

    let mut changed = base.clone();
    changed.collapsed_group_preview = true;
    assert!(!base.is_equivalent(&changed));

    let mut changed = base.clone();
    changed.stack_depth = 2;
    assert!(!base.is_equivalent(&changed));

    let mut changed = base.clone();
    changed.is_active = false;
    assert!(!base.is_equivalent(&changed));

    let mut changed = base.clone();
    changed.presentation.show_thumbnail = true;
    assert!(!base.is_equivalent(&changed));

    let mut changed = base.clone();
    changed.presentation.reduced_motion = true;
    assert!(!base.is_equivalent(&changed));

    let mut changed = base;
    changed.notification = Some(notification(1));
    assert!(!RowData::notification(
        group,
        view,
        false,
        0,
        false,
        true,
        RowPresentation {
            received_at_ms: 12,
            show_metadata: true,
            show_thumbnail: false,
            ..RowPresentation::default()
        },
    )
    .is_equivalent(&changed));
}

#[test]
fn cards_match_only_shared_or_missing_snapshots() {
    let left = notification(1);
    let right = notification(1);

    assert!(RowData::same_notification(
        RowKind::Notification,
        &None,
        &None
    ));
    assert!(RowData::same_notification(
        RowKind::Notification,
        &Some(left.clone()),
        &Some(left.clone())
    ));
    assert!(!RowData::same_notification(
        RowKind::Notification,
        &Some(left),
        &Some(right)
    ));
    assert!(!RowData::same_notification(
        RowKind::Notification,
        &Some(notification(2)),
        &None
    ));
    assert!(!RowData::same_notification(
        RowKind::Notification,
        &None,
        &Some(notification(2))
    ));
}

#[test]
fn header_refreshes_only_when_its_identity_or_layout_changes() {
    let header = RowItem::new(RowData::group_header(
        Rc::from("terminal"),
        1,
        false,
        notification(3),
        RowPresentation::default(),
    ));
    let updates = Rc::new(Cell::new(0));
    let signals = updates.clone();
    header.connect_local("updated", false, move |_| {
        signals.set(signals.get() + 1);
        None
    });

    let mut changed = header.data();
    let next = Rc::make_mut(changed.notification.as_mut().expect("sample"));
    next.generation += 1;
    next.body = "Transfer 45%".into();
    header.update(changed);
    assert_eq!(
        updates.get(),
        0,
        "updates to the card must leave its header alone"
    );
    assert_eq!(
        header
            .data()
            .notification
            .expect("latest sample")
            .generation,
        4
    );

    let mut changed = header.data();
    Rc::make_mut(changed.notification.as_mut().expect("sample"))
        .image
        .claimed_theme_icon = "terminal".into();
    header.update(changed);
    assert_eq!(
        updates.get(),
        1,
        "the badge must refresh when icon hints change"
    );
    let mut changed = header.data();
    Rc::make_mut(changed.notification.as_mut().expect("sample"))
        .attribution
        .claimed_name = "Another app".into();
    header.update(changed);
    assert_eq!(updates.get(), 2, "trust and attribution must stay current");
    let mut changed = header.data();
    changed.count += 1;
    header.update(changed);
    assert_eq!(updates.get(), 3);
}

#[test]
fn only_plain_replacements_with_stable_layout_use_text_refresh() {
    let data = RowData::notification(
        Rc::from("terminal"),
        notification(7),
        false,
        0,
        false,
        true,
        RowPresentation::default(),
    );
    let item = RowItem::new(data.clone());
    let text_only = Rc::new(Cell::new(false));
    let seen = text_only.clone();
    item.connect_local("updated", false, move |args| {
        seen.set(
            args.get(1)
                .and_then(|arg| arg.get::<bool>().ok())
                .unwrap_or(false),
        );
        None
    });
    let mut next = data;
    let message = Rc::make_mut(next.notification.as_mut().expect("notification"));
    message.generation += 1;
    message.summary = "changed".into();
    next.presentation.received_at_ms = 8000;
    item.update(next.clone());
    assert!(text_only.get());
    next.presentation.layout.row_spacing += 1;
    item.update(next.clone());
    assert!(!text_only.get());
    let message = Rc::make_mut(next.notification.as_mut().expect("notification"));
    message.actions.push(unixnotis_core::Action {
        key: "default".into(),
        label: "Open".into(),
    });
    item.update(next);
    assert!(!text_only.get());
}
