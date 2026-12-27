//! Popup action ordering and dispatch

use super::commands::try_send_command;
use crate::dbus::UiCommand;
use gtk::prelude::*;
use unixnotis_ui::presentation::default_activation::mark_interactive;
use unixnotis_ui::presentation::{connect_action_button, ActionView, NotificationPresentation};

pub(super) fn build_action_row(
    command_tx: &tokio::sync::mpsc::Sender<UiCommand>,
    notification: unixnotis_core::NotificationKey,
    view: &NotificationPresentation,
    max_primary_actions: usize,
) -> Option<gtk::Box> {
    if view.actions.primary.is_empty() && view.actions.overflow.is_empty() {
        return None;
    }

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    actions.add_css_class("unixnotis-popup-actions");
    let mut available_actions = view
        .actions
        .primary
        .iter()
        .chain(&view.actions.overflow)
        .peekable();
    for action in available_actions.by_ref().take(max_primary_actions) {
        actions.append(&build_action_button(command_tx, notification, action, None));
    }
    // Preserve the shared model's order and policy for every remaining action
    if available_actions.peek().is_some() {
        actions.append(&build_overflow_menu(
            command_tx,
            notification,
            available_actions,
        ));
    }
    Some(actions)
}

fn build_action_button(
    command_tx: &tokio::sync::mpsc::Sender<UiCommand>,
    notification: unixnotis_core::NotificationKey,
    action: &ActionView,
    popover: Option<&gtk::Popover>,
) -> gtk::Button {
    let button = gtk::Button::with_label(&action.label);
    button.add_css_class("unixnotis-popup-action");
    mark_interactive(&button);
    let action_key = action.key.clone();
    let tx = command_tx.clone();
    // The popover owns its buttons, so the signal must only borrow it weakly
    let popover = popover.map(gtk::Popover::downgrade);
    connect_action_button(
        &button,
        action.policy,
        || true,
        move |confirmed| {
            // Menus close only after an action passes its confirmation policy
            if let Some(popover) = popover.as_ref().and_then(gtk::glib::WeakRef::upgrade) {
                popover.popdown();
            }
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

fn build_overflow_menu<'a>(
    command_tx: &tokio::sync::mpsc::Sender<UiCommand>,
    notification: unixnotis_core::NotificationKey,
    overflow_actions: impl Iterator<Item = &'a ActionView>,
) -> gtk::MenuButton {
    let menu = gtk::MenuButton::new();
    menu.set_icon_name("view-more-symbolic");
    menu.set_tooltip_text(Some("More actions"));
    menu.add_css_class("unixnotis-popup-action-overflow");
    mark_interactive(&menu);

    let popover = gtk::Popover::new();
    let list = gtk::Box::new(gtk::Orientation::Vertical, 4);
    list.add_css_class("unixnotis-popup-action-overflow-list");
    for action in overflow_actions {
        list.append(&build_action_button(
            command_tx,
            notification,
            action,
            Some(&popover),
        ));
    }
    popover.set_child(Some(&list));
    menu.set_popover(Some(&popover));
    menu
}

#[cfg(test)]
#[path = "tests/actions.rs"]
mod tests;
