//! Reply action availability and row binding tests

use std::rc::Rc;

use gtk::prelude::*;
use unixnotis_core::{Action, InlineReply, InlineReplyPolicy};

use crate::ui::icons::IconResolver;
use crate::ui::notifications::test_support::init_gtk;

use super::support::reply_notification;
use super::{
    build_inline_reply, build_notification_row, configure_inline_reply,
    connect_inline_reply_button, row_data, sample_notification, update_notification_row, RowFlags,
};

#[gtk::test]
fn inline_reply_is_available_only_for_a_live_explicit_reply_action() {
    init_gtk();
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(4);
    let (_root, row) = build_notification_row(command_tx.clone());
    let mut notification = sample_notification();
    notification.actions = vec![
        Action {
            key: "inline-reply".to_string(),
            label: "Reply".to_string(),
        },
        Action {
            key: "inline-reply".to_string(),
            label: "Duplicate reply".to_string(),
        },
    ];
    notification.inline_reply = InlineReply {
        available: true,
        label: "Reply".to_string(),
        placeholder: "Write back".to_string(),
        submit_label: "Send now".to_string(),
        submit_icon: String::new(),
    };

    update_notification_row(
        &row,
        &row_data(
            Rc::new(notification.clone()),
            RowFlags {
                is_active: true,
                ..Default::default()
            },
        ),
        &IconResolver::new(),
        &command_tx,
    );
    let button = row
        .actions_box
        .first_child()
        .expect("reply action")
        .downcast::<gtk::Button>()
        .expect("reply child should be a button");
    assert!(button.next_sibling().is_none());
    button.emit_clicked();
    let editor = row.inline_reply.get().expect("eligible reply editor");
    assert!(editor.revealer.reveals_child());
    assert_eq!(
        editor.entry.placeholder_text().as_deref(),
        Some("Write back")
    );

    update_notification_row(
        &row,
        &row_data(Rc::new(notification), RowFlags::default()),
        &IconResolver::new(),
        &command_tx,
    );
    assert!(!editor.revealer.reveals_child());
    assert!(row.actions_box.first_child().is_none());
}

#[gtk::test]
fn reply_action_ignores_unbound_submitted_and_replaced_forms() {
    init_gtk();
    let (command_tx, mut command_rx) = tokio::sync::mpsc::channel(4);
    let widgets = build_inline_reply(command_tx);
    let action = gtk::Button::new();
    connect_inline_reply_button(&action, &widgets);

    action.emit_clicked();
    assert!(!widgets.revealer.reveals_child());

    let notification = reply_notification(
        41,
        InlineReply {
            available: true,
            ..InlineReply::default()
        },
    );
    configure_inline_reply(&widgets, &notification);
    let live = gtk::Button::new();
    connect_inline_reply_button(&live, &widgets);
    widgets.entry.set_text("Pending");
    widgets.entry.emit_activate();
    let _pending = command_rx.try_recv().expect("pending reply command");
    live.emit_clicked();
    assert!(!widgets.revealer.reveals_child());

    let mut next = notification;
    Rc::make_mut(&mut next).generation += 1;
    configure_inline_reply(&widgets, &next);
    live.emit_clicked();
    assert!(
        !widgets.revealer.reveals_child(),
        "a delayed click targets the old generation"
    );
}

#[gtk::test]
fn reply_editor_is_created_only_for_live_allowed_replies() {
    init_gtk();
    let (tx, _rx) = tokio::sync::mpsc::channel(4);
    let (_root, row) = build_notification_row(tx.clone());
    let resolver = IconResolver::new();
    let mut notification = reply_notification(
        19,
        InlineReply {
            available: true,
            ..Default::default()
        },
    );
    let bind = |snapshot: &Rc<unixnotis_core::NotificationView>, is_active| {
        let data = row_data(
            snapshot.clone(),
            RowFlags {
                is_active,
                ..Default::default()
            },
        );
        update_notification_row(&row, &data, &resolver, &tx);
    };
    let editor = || row.card.last_child().and_downcast::<gtk::Revealer>();
    bind(&notification, false);
    assert!(
        editor().is_none(),
        "history must not construct a hidden editor"
    );
    Rc::make_mut(&mut notification).inline_reply_policy = InlineReplyPolicy::Deny;
    bind(&notification, true);
    assert!(editor().is_none(), "denied replies need no editor");

    Rc::make_mut(&mut notification).inline_reply_policy = InlineReplyPolicy::Allow;
    let action = Rc::make_mut(&mut notification)
        .actions
        .pop()
        .expect("reply action");
    bind(&notification, true);
    assert!(editor().is_none(), "metadata alone must not grant replies");
    Rc::make_mut(&mut notification).actions.push(action);
    bind(&notification, true);
    let first = editor().expect("an enabled reply must have a form");
    let form = row.inline_reply.get().expect("reply editor");
    form.entry.set_text("Live draft");
    first.set_reveal_child(true);
    bind(&notification, false);
    assert!(form.entry.text().is_empty());
    assert!(form.state.bound.get().is_none());
    assert!(!form.send_button.is_sensitive());
    assert!(!first.reveals_child());
    assert!(
        !first.get_visible(),
        "recycled rows must release the form's spacing"
    );
    bind(&notification, true);
    assert_eq!(editor().as_ref(), Some(&first));
    assert!(first.get_visible());
}

#[gtk::test]
fn dropping_form_releases_widgets_and_command_channel() {
    init_gtk();
    let (tx, rx) = tokio::sync::mpsc::channel(4);
    let form = build_inline_reply(tx);
    let entry = form.entry.downgrade();
    let button = form.send_button.downgrade();
    let revealer = form.revealer.downgrade();
    drop(form);
    assert!(revealer.upgrade().is_none());
    assert!(button.upgrade().is_none());
    assert!(entry.upgrade().is_none());
    assert!(rx.is_closed());
}
