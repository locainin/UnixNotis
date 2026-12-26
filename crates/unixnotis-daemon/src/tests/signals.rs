//! Subscribe to signals from one isolated test daemon

use futures_util::TryStreamExt;
use std::time::Duration;
use unixnotis_core::{CONTROL_INTERFACE, CONTROL_OBJECT_PATH};
use zbus::message::Type;
use zbus::{Connection, MatchRule, Message, MessageStream};

use crate::daemon::{DaemonState, NOTIFICATIONS_OBJECT_PATH};

async fn signal_stream(
    state: &DaemonState,
    path: &str,
    interface: &str,
    member: &str,
) -> MessageStream {
    let receiver = Connection::session().await.expect("receiver session bus");
    let sender = state
        .connection()
        .unique_name()
        .expect("daemon connection has unique name")
        .to_string();
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(sender.as_str())
        .expect("sender")
        .path(path)
        .expect("path")
        .interface(interface)
        .expect("interface")
        .member(member)
        .expect("member")
        .build();
    MessageStream::for_match_rule(rule, &receiver, Some(8))
        .await
        .expect("signal stream")
}

pub async fn control_signal_stream(state: &DaemonState, member: &str) -> MessageStream {
    signal_stream(state, CONTROL_OBJECT_PATH, CONTROL_INTERFACE, member).await
}

pub async fn notifications_signal_stream(state: &DaemonState, member: &str) -> MessageStream {
    signal_stream(
        state,
        NOTIFICATIONS_OBJECT_PATH,
        "org.freedesktop.Notifications",
        member,
    )
    .await
}

pub async fn next_signal(stream: &mut MessageStream) -> Message {
    tokio::time::timeout(Duration::from_millis(500), stream.try_next())
        .await
        .expect("signal should arrive before timeout")
        .expect("signal stream should stay open")
        .expect("signal message")
}

pub async fn assert_no_signal(stream: &mut MessageStream) {
    assert!(
        tokio::time::timeout(Duration::from_millis(100), stream.try_next())
            .await
            .is_err(),
        "signal should not be emitted"
    );
}
