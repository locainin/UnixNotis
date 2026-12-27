use super::build_inline_reply;
use crate::dbus::UiCommand;
use gtk::prelude::*;
use unixnotis_core::{Action, NotificationView};
use unixnotis_ui::presentation::NotificationPresentation;

#[gtk::test]
fn reply_retries_after_failure_and_prevents_duplicate_submission() {
    let notification = reply_notification();
    let view = NotificationPresentation::from_view_at(&notification, 1_000);
    let (command_tx, mut command_rx) = tokio::sync::mpsc::channel(1);
    let widget =
        build_inline_reply(&notification, &view, &command_tx, 0).expect("verified reply editor");
    let reveal = widget
        .first_child()
        .and_downcast::<gtk::Button>()
        .expect("reply button");
    let revealer = widget
        .last_child()
        .and_downcast::<gtk::Revealer>()
        .expect("reply revealer");

    assert_eq!(revealer.transition_duration(), 0);
    reveal.emit_clicked();
    assert!(revealer.reveals_child());
    assert!(command_rx.try_recv().is_err());

    let form = revealer
        .child()
        .and_downcast::<gtk::Box>()
        .expect("reply form");
    let input_row = form
        .first_child()
        .and_downcast::<gtk::Box>()
        .expect("reply input row");
    let entry = input_row
        .first_child()
        .and_downcast::<gtk::Entry>()
        .expect("reply entry");
    let send = entry
        .next_sibling()
        .and_downcast::<gtk::Button>()
        .expect("send button");
    let error = form
        .last_child()
        .and_downcast::<gtk::Label>()
        .expect("reply error");
    entry.set_text("  ");
    assert!(!send.is_sensitive());
    entry.set_text(" On my way ");
    assert!(send.is_sensitive());
    entry.emit_activate();

    let UiCommand::Reply {
        id,
        generation,
        text,
        outcome,
    } = command_rx.try_recv().expect("reply command")
    else {
        panic!("expected reply command");
    };
    assert_eq!(id, notification.id);
    assert_eq!(generation, notification.generation);
    assert_eq!(text, "On my way");
    assert!(!entry.is_sensitive());
    send.emit_clicked();
    assert!(command_rx.try_recv().is_err());

    outcome
        .send(Err("Retry".to_string()))
        .expect("reply receiver");
    drain_events();
    assert!(error.is_visible());
    assert_eq!(error.text(), "Retry");
    assert_eq!(entry.text(), " On my way ");
    assert!(send.is_sensitive());

    send.emit_clicked();
    let UiCommand::Reply { outcome, .. } = command_rx.try_recv().expect("retry command") else {
        panic!("expected reply command");
    };
    outcome.send(Ok(())).expect("reply receiver");
    drain_events();
    assert!(entry.text().is_empty());
    assert!(!send.is_sensitive());
    assert!(!revealer.reveals_child());
}

fn drain_events() {
    let context = gtk::glib::MainContext::default();
    while context.pending() {
        context.iteration(false);
    }
}

#[gtk::test]
fn dropping_reply_editor_releases_command_sender() {
    let notification = reply_notification();
    let view = NotificationPresentation::from_view_at(&notification, 1_000);
    let (tx, rx) = tokio::sync::mpsc::channel(1);
    let editor = build_inline_reply(&notification, &view, &tx, 0).expect("reply editor");
    drop(tx);
    drop(editor);
    assert!(rx.is_closed());
}

#[gtk::test]
fn denied_reply_policy_hides_editor() {
    let mut notification = reply_notification();
    notification.inline_reply_policy = unixnotis_core::InlineReplyPolicy::Deny;
    let view = NotificationPresentation::from_view_at(&notification, 1_000);
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(1);

    assert!(build_inline_reply(&notification, &view, &command_tx, 0).is_none());
}

fn reply_notification() -> NotificationView {
    let mut view = crate::ui::entry::support::notification();
    view.inline_reply.available = true;
    view.actions.push(Action {
        key: "inline-reply".into(),
        label: "Reply".into(),
    });
    view
}
