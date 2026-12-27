use zbus::Message;

pub(super) fn notify_header_message() -> Message {
    Message::method_call("/org/freedesktop/Notifications", "Notify")
        .interface("org.freedesktop.Notifications")
        .sender(":1.42")
        .build(&())
        .expect("message")
}
