//! Popup row construction and bounded label handling

mod actions;
mod activation;
mod build;
mod commands;
mod layout;
mod reply;
mod visibility;
mod widgets;

pub(in crate::ui) use build::PopupEntry;
pub(in crate::ui) use commands::try_send_command;
pub(in crate::ui) use visibility::PopupVisibilityBinding;
