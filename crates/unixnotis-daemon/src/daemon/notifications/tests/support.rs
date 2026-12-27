use zbus::Message;

pub(super) fn notify_header_message() -> Message {
    Message::method("/org/freedesktop/Notifications", "Notify")
        .expect("method builder")
        .interface("org.freedesktop.Notifications")
        .expect("interface")
        .sender(":1.42")
        .expect("sender")
        .build(&())
        .expect("message")
}
