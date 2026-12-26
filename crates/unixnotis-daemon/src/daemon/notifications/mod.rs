//! D-Bus server for org.freedesktop.Notifications

mod avatar;
mod capabilities;
mod close;
mod flow;
mod flow_control;
mod ingress;
mod interface;
mod limits;
mod metrics;
mod notify_body;
mod payload;
mod quota;
mod reply_lifecycle;
mod wire_hints;

pub(in crate::daemon) use flow_control::{
    notification_signal_mode_for_sender, NotificationBurstState, NotificationSignalMode,
};
pub use ingress::NotificationIngress;
pub use interface::NotificationServer;

#[cfg(test)]
#[path = "tests/support.rs"]
mod test_support;
