//! Notification action button rebuilding and dispatch

use std::borrow::Cow;
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use tokio::sync::mpsc;
use tracing::debug;
use unixnotis_core::NotificationView;
use unixnotis_ui::presentation::{
    connect_action_button, NotificationPresentation, ReplyPresentation,
};

use crate::control::UiCommand;
use crate::ui::panel::behavior::input::ClickCooldown;
use crate::ui::try_send_command;

use super::super::reply::{
    build_inline_reply, configure_inline_reply, connect_inline_reply_button,
};
use super::super::state::{NotificationRowWidgets, MAX_ACTION_LABEL_CHARS};
use super::labels::clamp_label_text;

const ACTION_BUTTON_GUARD_MS: u64 = 180;

pub(super) fn clamp_action_label_text(text: &str) -> Cow<'_, str> {
    // Action text uses the same clamp rule every time so row width stays stable
    // This keeps the panel from being stretched by one bad button label
    clamp_label_text(text, MAX_ACTION_LABEL_CHARS)
}

pub(super) fn update_actions(
    row: &NotificationRowWidgets,
    command_tx: &mpsc::Sender<UiCommand>,
    notification: &Rc<NotificationView>,
    presentation: &NotificationPresentation,
    is_active: bool,
) -> bool {
    if visible_action_count_from(presentation, is_active) == 0 {
        if row.actions_box.get_visible() {
            clear_actions(row);
        }
        return false;
    }

    // Reuse only bindings for the exact immutable snapshot. A replacement may keep
    // its id and labels while changing an action target, permission or reply draft
    if row
        .action_snapshot
        .borrow()
        .upgrade()
        .is_some_and(|bound| Rc::ptr_eq(&bound, notification))
    {
        return true;
    }
    clear_actions(row);
    *row.action_snapshot.borrow_mut() = Rc::downgrade(notification);
    row.actions_box.set_visible(true);

    if presentation.trust.reply == ReplyPresentation::Available {
        let editor = row.inline_reply.get_or_init(|| {
            let editor = build_inline_reply(command_tx.clone());
            row.card.append(&editor.revealer);
            editor
        });
        configure_inline_reply(editor, notification);
        editor.revealer.set_visible(true);
        let action_label = notification
            .actions
            .iter()
            .find(|action| action.key == "inline-reply")
            .map(|action| action.label.as_str())
            .unwrap_or_default();
        let label = if !notification.inline_reply.label.is_empty() {
            notification.inline_reply.label.as_str()
        } else if !action_label.is_empty() {
            action_label
        } else {
            "Reply"
        };
        let button = gtk::Button::with_label(clamp_action_label_text(label).as_ref());
        button.add_css_class("unixnotis-panel-action");
        button.add_css_class("unixnotis-notification-action");
        connect_inline_reply_button(&button, editor);
        row.actions_box.append(&button);
    }

    for action in &presentation.actions.primary {
        let button = build_action_button(command_tx, notification.key(), action);
        row.actions_box.append(&button);
    }
    if !presentation.actions.overflow.is_empty() {
        row.actions_box.append(&build_overflow_menu(
            command_tx,
            notification.key(),
            &presentation.actions.overflow,
        ));
    }
    if let Some(default_key) = hidden_default_action_key(presentation) {
        row.actions_box.append(&build_default_action_button(
            command_tx,
            notification.key(),
            default_key,
        ));
    }
    true
}

pub(super) fn clear_actions(row: &NotificationRowWidgets) {
    // Discard the snapshot before invalidating any widget-bound callbacks
    row.action_snapshot.take();
    if let Some(editor) = row.inline_reply.get() {
        editor.reset_for_recycle();
        editor.revealer.set_visible(false);
    }
    row.actions_box.set_visible(false);
    while let Some(child) = row.actions_box.first_child() {
        row.actions_box.remove(&child);
    }
}

fn hidden_default_action_key(presentation: &NotificationPresentation) -> Option<&str> {
    // A labeled default is already rendered as a normal action button
    let visible_default = presentation
        .actions
        .primary
        .iter()
        .chain(&presentation.actions.overflow)
        .any(|action| action.key == "default");
    (!visible_default)
        .then_some(presentation.actions.default_key.as_deref())
        .flatten()
}

fn build_default_action_button(
    command_tx: &mpsc::Sender<UiCommand>,
    notification: unixnotis_core::NotificationKey,
    action_key: &str,
) -> gtk::Button {
    let button = gtk::Button::from_icon_name("document-open-symbolic");
    button.add_css_class("unixnotis-panel-action");
    button.add_css_class("unixnotis-notification-action");
    button.add_css_class("unixnotis-panel-default-action");
    button.set_tooltip_text(Some("Open notification"));
    button.update_property(&[gtk::accessible::Property::Label("Open notification")]);
    let action_key = action_key.to_string();
    let tx = command_tx.clone();
    let action_gate = ClickCooldown::new(Duration::from_millis(ACTION_BUTTON_GUARD_MS));
    button.connect_clicked(move |_| {
        if !action_gate.try_start() {
            return;
        }
        try_send_command(
            &tx,
            UiCommand::InvokeAction {
                notification,
                action_key: action_key.clone(),
                confirmed: false,
            },
        );
    });
    button
}

fn build_action_button(
    command_tx: &mpsc::Sender<UiCommand>,
    notification: unixnotis_core::NotificationKey,
    action: &unixnotis_ui::presentation::ActionView,
) -> gtk::Button {
    // Bound action text before GTK measures the button
    let button = gtk::Button::with_label(clamp_action_label_text(&action.label).as_ref());
    button.add_css_class("unixnotis-panel-action");
    button.add_css_class("unixnotis-notification-action");
    let action_key = action.key.clone();
    let tx = command_tx.clone();
    let action_gate = ClickCooldown::new(Duration::from_millis(ACTION_BUTTON_GUARD_MS));
    connect_action_button(
        &button,
        action.policy,
        move || action_gate.try_start(),
        move |confirmed| {
            debug!(
                id = notification.id,
                generation = notification.generation,
                action = %action_key,
                "action invoked"
            );
            // The closure keeps its own key copy so the button can outlive the loop frame
            try_send_command(
                &tx,
                UiCommand::InvokeAction {
                    notification,
                    action_key: action_key.clone(),
                    confirmed,
                },
            );
        },
    );
    button
}

fn build_overflow_menu(
    command_tx: &mpsc::Sender<UiCommand>,
    notification: unixnotis_core::NotificationKey,
    actions: &[unixnotis_ui::presentation::ActionView],
) -> gtk::MenuButton {
    let menu = gtk::MenuButton::new();
    menu.set_icon_name("view-more-symbolic");
    menu.set_tooltip_text(Some("More actions"));
    menu.add_css_class("unixnotis-panel-action-overflow");

    let popover = gtk::Popover::new();
    let list = gtk::Box::new(gtk::Orientation::Vertical, 4);
    list.add_css_class("unixnotis-panel-action-overflow-list");
    for action in actions {
        list.append(&build_action_button(command_tx, notification, action));
    }
    popover.set_child(Some(&list));
    menu.set_popover(Some(&popover));
    menu
}

pub(super) fn visible_action_count_from(
    presentation: &NotificationPresentation,
    is_active: bool,
) -> usize {
    if !is_active {
        return 0;
    }
    let regular = presentation.actions.primary.len() + presentation.actions.overflow.len();
    let reply = presentation.trust.reply == ReplyPresentation::Available;
    let blank_default = hidden_default_action_key(presentation).is_some();
    regular + usize::from(reply) + usize::from(blank_default)
}
