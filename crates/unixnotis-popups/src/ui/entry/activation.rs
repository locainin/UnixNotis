//! Whole-card default action activation and interactive-child isolation

use unixnotis_core::NotificationKey;
use unixnotis_ui::presentation::default_activation::{
    connect_default_activation, DefaultActionTarget,
};

use super::commands::try_send_command;
use crate::dbus::UiCommand;
use unixnotis_ui::presentation::NotificationPresentation;

pub(super) fn connect_default_action(
    root: &gtk::Box,
    notification: NotificationKey,
    view: &NotificationPresentation,
    command_tx: &tokio::sync::mpsc::Sender<UiCommand>,
) {
    let Some(action_key) = view.actions.default_key.clone() else {
        return;
    };
    let click_tx = command_tx.clone();
    let binding = connect_default_activation(root, move |notification, action_key| {
        try_send_command(
            &click_tx,
            UiCommand::InvokeAction {
                notification,
                action_key,
                confirmed: false,
            },
        );
    });
    binding.set_target(Some(DefaultActionTarget {
        notification,
        action_key,
    }));
}

#[cfg(test)]
#[path = "tests/activation.rs"]
mod tests;
