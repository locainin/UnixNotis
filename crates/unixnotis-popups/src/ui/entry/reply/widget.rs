//! GTK construction and input wiring for one popup reply editor

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use unixnotis_core::NotificationView;

use super::lifecycle::{
    bounded_reply_text, cancel_reply, submit_reply, ReplySubmission, MAX_REPLY_CHARS,
};
use crate::dbus::UiCommand;
use unixnotis_ui::presentation::default_activation::mark_interactive;
use unixnotis_ui::presentation::{NotificationKind, NotificationPresentation, ReplyPresentation};

// Keep the live editor together so a restyle preserves the draft and any pending submission
pub(in crate::ui) struct ReplyEditor {
    pub(in crate::ui) root: gtk::Box,
    pub(in crate::ui) input: gtk::Entry,
    pub(in crate::ui::entry) revealer: gtk::Revealer,
}

pub(in crate::ui::entry) fn build_inline_reply(
    notification: &NotificationView,
    view: &NotificationPresentation,
    command_tx: &tokio::sync::mpsc::Sender<UiCommand>,
    duration_ms: u32,
) -> Option<ReplyEditor> {
    if view.kind != NotificationKind::Communication
        || view.trust.reply != ReplyPresentation::Available
    {
        return None;
    }

    let root = gtk::Box::new(gtk::Orientation::Vertical, 4);
    root.add_css_class("unixnotis-popup-inline-reply");
    mark_interactive(&root);
    let hints = &notification.inline_reply;
    let reveal = gtk::Button::with_label(label_or(&hints.label, "Reply"));
    reveal.add_css_class("unixnotis-popup-action");
    root.append(&reveal);

    let revealer = gtk::Revealer::new();
    revealer.set_reveal_child(false);
    revealer.set_transition_type(gtk::RevealerTransitionType::SlideDown);
    revealer.set_transition_duration(duration_ms);
    let form = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let input_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let entry = gtk::Entry::new();
    entry.set_hexpand(true);
    entry.set_max_length(MAX_REPLY_CHARS);
    entry.set_placeholder_text(Some(label_or(&hints.placeholder, "Write a reply")));
    entry.add_css_class("unixnotis-popup-reply-entry");
    let send = gtk::Button::with_label(label_or(&hints.submit_label, "Send"));
    send.set_sensitive(false);
    send.add_css_class("unixnotis-popup-action");
    let cancel = gtk::Button::with_label("Cancel");
    cancel.add_css_class("unixnotis-popup-action");
    let error = gtk::Label::new(None);
    error.set_xalign(0.0);
    error.set_wrap(true);
    error.set_visible(false);
    error.add_css_class("unixnotis-popup-reply-error");

    input_row.append(&entry);
    input_row.append(&send);
    input_row.append(&cancel);
    form.append(&input_row);
    form.append(&error);
    revealer.set_child(Some(&form));
    root.append(&revealer);

    let submitted = Rc::new(Cell::new(false));
    connect_reveal(&reveal, &revealer, &entry, &submitted);
    connect_validation(&entry, &send, &error, &submitted);
    connect_submission(
        notification,
        &entry,
        &revealer,
        &send,
        &error,
        &submitted,
        command_tx,
    );
    connect_cancel(&entry, &revealer, &cancel, &error, &submitted);

    Some(ReplyEditor {
        root,
        input: entry,
        revealer,
    })
}

fn connect_reveal(
    button: &gtk::Button,
    revealer: &gtk::Revealer,
    entry: &gtk::Entry,
    submitted: &Rc<Cell<bool>>,
) {
    let revealer = revealer.clone();
    let entry = entry.clone();
    let submitted = Rc::clone(submitted);
    button.connect_clicked(move |_| {
        // Opening the editor is local-only and never sends an application signal
        if submitted.get() {
            return;
        }
        revealer.set_reveal_child(true);
        entry.grab_focus();
    });
}

fn connect_validation(
    entry: &gtk::Entry,
    send: &gtk::Button,
    error: &gtk::Label,
    submitted: &Rc<Cell<bool>>,
) {
    let send = send.clone();
    let error = error.clone();
    let submitted = Rc::clone(submitted);
    entry.connect_changed(move |entry| {
        error.set_visible(false);
        let valid = bounded_reply_text(&entry.text()).is_some();
        send.set_sensitive(valid && !submitted.get());
        entry.set_tooltip_text(
            (!valid && !entry.text().trim().is_empty())
                .then_some("Reply text must be one line and no larger than 4 KiB"),
        );
    });
}

fn connect_submission(
    notification: &NotificationView,
    entry: &gtk::Entry,
    revealer: &gtk::Revealer,
    send: &gtk::Button,
    error: &gtk::Label,
    submitted: &Rc<Cell<bool>>,
    command_tx: &tokio::sync::mpsc::Sender<UiCommand>,
) {
    let id = notification.id;
    let generation = notification.generation;
    let command_tx = command_tx.clone();
    let submitted = Rc::clone(submitted);
    let error = error.clone();
    // The entry owns the send button through validation and keyboard activation
    // The button must not retain either the entry or its parent revealer
    let input = entry.downgrade();
    let revealer = revealer.downgrade();
    send.connect_clicked(move |send| {
        let (Some(entry), Some(revealer)) = (input.upgrade(), revealer.upgrade()) else {
            return;
        };
        submit_reply(ReplySubmission {
            id,
            generation,
            entry: &entry,
            revealer: &revealer,
            send,
            error: &error,
            submitted: &submitted,
            command_tx: &command_tx,
        });
    });

    let send = send.clone();
    entry.connect_activate(move |_| send.emit_clicked());
}

fn connect_cancel(
    entry: &gtk::Entry,
    revealer: &gtk::Revealer,
    cancel: &gtk::Button,
    error: &gtk::Label,
    submitted: &Rc<Cell<bool>>,
) {
    let input = entry.downgrade();
    let revealer = revealer.downgrade();
    let error = error.clone();
    let submitted = Rc::clone(submitted);
    cancel.connect_clicked(move |_| {
        if let (Some(entry), Some(revealer)) = (input.upgrade(), revealer.upgrade()) {
            cancel_reply(&entry, &revealer, &error, &submitted);
        }
    });

    let cancel = cancel.clone();
    let controller = gtk::EventControllerKey::new();
    controller.connect_key_pressed(move |_, key, _, _| {
        if key != gtk::gdk::Key::Escape {
            return gtk::glib::Propagation::Proceed;
        }
        cancel.emit_clicked();
        gtk::glib::Propagation::Stop
    });
    entry.add_controller(controller);
}

fn label_or<'a>(label: &'a str, fallback: &'static str) -> &'a str {
    if label.trim().is_empty() {
        fallback
    } else {
        label
    }
}
