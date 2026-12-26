//! Bounded notification payload construction

mod build;
mod sanitize;
mod visuals;

pub(super) use build::{build_notification, NotificationInput};
pub(super) use sanitize::{owned_to_string, sanitize_hints_for_storage};
pub(super) use visuals::{
    materialize_sender_visual, sender_visual_path_allowed, sender_visual_role, SenderVisualRole,
    CONVERSATION_AVATAR_TIMEOUT, MAX_STORED_AVATAR_DIMENSION, MAX_STORED_CONTENT_DIMENSION,
};

#[cfg(test)]
mod tests;
