//! Popup row construction and bounded label handling

mod actions;
mod activation;
mod build;
mod commands;
mod layout;
mod reply;
#[cfg(test)]
#[path = "tests/support.rs"]
mod support;
mod visibility;
mod widgets;

pub(in crate::ui) use build::PopupEntry;
pub(in crate::ui) use commands::try_send_command;
pub(in crate::ui) use visibility::PopupVisibilityBinding;
