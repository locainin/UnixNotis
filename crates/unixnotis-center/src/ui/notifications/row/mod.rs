//! Notification, group and empty-state rows for the list factory

mod build;
pub(super) mod empty;
pub(super) mod group;
pub(super) mod layout;
mod reply;
mod stack;
mod state;
#[cfg(test)]
#[path = "tests/support.rs"]
mod test_support;
mod update;

// The list factory only needs the stable notification-row entry points
// Re-export them here so callers do not need to know the internal file split
pub(super) use self::build::build_notification_row;
pub(super) use self::state::NotificationRowWidgets;
pub(super) use self::update::{clear_notification_row, update_notification_row};
