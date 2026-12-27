//! Shared raw Notify message fixture

use std::collections::HashMap;

use zbus::wire::OwnedVariant;
use zbus::Message;

pub(super) fn notify_message(
    app_name: &str,
    app_icon: &str,
    summary: &str,
    body: &str,
    actions: Vec<String>,
    hints: HashMap<String, OwnedVariant>,
) -> Message {
    Message::method_call("/org/freedesktop/Notifications", "Notify")
        .interface("org.freedesktop.Notifications")
        .build(&(
            app_name, 0_u32, app_icon, summary, body, actions, hints, 0_i32,
        ))
        .expect("Notify message")
}
