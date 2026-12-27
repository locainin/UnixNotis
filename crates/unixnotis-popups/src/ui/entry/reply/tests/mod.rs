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
    let widget = build_inline_reply(&notification, &view, &command_tx, 0)
        .expect("verified reply editor")
        .root;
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
    let mut view = crate::support::notification();
    view.inline_reply.available = true;
    view.actions.push(Action {
        key: "inline-reply".into(),
        label: "Reply".into(),
    });
    view
}

#[gtk::test]
fn draft_survives_layout_and_style_changes_but_never_a_replacement() {
    use crate::dbus::UiEvent;
    use crate::ui::UiState;
    use unixnotis_core::Config;

    let (mut state, _rx) =
        crate::ui::support::popup_state("org.unixnotis.PopupDraftReload", Config::default());
    let folder = tempfile::tempdir().expect("temporary config directory");
    state.config_path = folder.path().join("config.toml");
    let notification = reply_notification();
    let id = notification.id;
    state.add_popup(notification.clone());
    let editor = |state: &UiState| {
        let root = &state.popups[&id]
            .widgets
            .as_ref()
            .expect("visible card")
            .root;
        find_entry(root.upcast_ref()).expect("inline reply editor")
    };
    let input = editor(&state);
    input.set_text("Draft in progress");

    std::fs::write(&state.config_path, "[popups]\nspacing = 19").expect("write config");
    state.handle_event(UiEvent::ConfigReload(
        unixnotis_ui::css::PendingReload::default(),
    ));
    assert_eq!(state.popup_stack.spacing(), 19);
    assert_eq!(editor(&state), input);

    // Changing card contents rebuilds the header and updates the existing reply transition
    std::fs::write(
        &state.config_path,
        "[popups]\ntimestamp_visible = false\ntransition_duration_ms = 316",
    )
    .expect("change card layout");
    state.handle_event(UiEvent::ConfigReload(
        unixnotis_ui::css::PendingReload::default(),
    ));
    assert_eq!(editor(&state), input);
    assert_eq!(input.text(), "Draft in progress");
    let revealer = input
        .ancestor(gtk::Revealer::static_type())
        .and_downcast::<gtk::Revealer>()
        .expect("reply revealer");
    assert_eq!(revealer.transition_duration(), 316);

    state.invalidate_icon_sources();
    state.update_popup(notification.clone(), true);
    assert_eq!(editor(&state), input);

    let mut replacement = notification;
    replacement.generation += 1;
    state.update_popup(replacement, true);
    assert!(editor(&state).text().is_empty());
}

fn find_entry(widget: &gtk::Widget) -> Option<gtk::Entry> {
    if let Some(entry) = widget.downcast_ref::<gtk::Entry>() {
        return Some(entry.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(entry) = find_entry(&current) {
            return Some(entry);
        }
        child = current.next_sibling();
    }
    None
}

#[gtk::test]
fn delivery_progress_keeps_the_draft_but_revoked_policy_drops_it() {
    use unixnotis_core::{Config, InlineReplyPolicy, PopupDeliveryStage};

    let (mut state, _rx) =
        crate::ui::support::popup_state("org.unixnotis.PopupReplyProgress", Config::default());
    let mut notification = reply_notification();
    notification.popup_hide_after_ms = 5_000;
    notification.popup_decision.delivery_stage = PopupDeliveryStage::RendererFetched;
    let id = notification.id;
    state.add_popup(notification.clone());
    let widgets = state.popups[&id].widgets.as_ref().expect("visible card");
    let root = widgets.root.clone();
    widgets
        .reply
        .as_ref()
        .expect("editor")
        .input
        .set_text("Draft");

    // A fresh snapshot includes the remaining lifetime and the latest acknowledgement
    notification.popup_hide_after_ms = 4_600;
    notification.popup_decision.delivery_stage = PopupDeliveryStage::Materialized;
    state.reconcile_seed(vec![notification.clone()], Some(vec![notification.key()]));
    let entry = &state.popups[&id];
    assert_eq!(entry.notification, notification);
    let widgets = entry.widgets.as_ref().expect("still visible");
    assert_eq!(
        widgets.reply.as_ref().expect("editor").input.text(),
        "Draft"
    );
    assert_eq!(widgets.root, root);

    notification.inline_reply_policy = InlineReplyPolicy::Deny;
    state.update_popup(notification, true);
    assert!(state.popups[&id]
        .widgets
        .as_ref()
        .expect("visible card")
        .reply
        .is_none());
}
