//! Shared notification presentation decisions for popup and panel clients

mod actions;
mod badges;
mod build;
mod confirmation;
pub mod default_activation;
mod identity;
mod interaction;
mod layout;
mod text;
mod types;

pub use badges::{apply_semantic_badge, build_semantic_badge, register_semantic_badges};
pub use build::{reusable_content, NotificationPresentation};
pub use confirmation::connect_action_button;
pub use interaction::{action_activation, ActionActivation};
pub use text::{
    clamp_label_text, has_visible_text, ACTION_LABEL_MAX_CHARS, APP_LABEL_MAX_CHARS,
    BODY_LABEL_MAX_CHARS, SUMMARY_LABEL_MAX_CHARS,
};
pub use types::{
    ActionPresentation, ActionView, BadgePresentation, IdentityPresentation, MediaPresentation,
    NotificationKind, ReplyPresentation, SenderVisualPresentation, ThumbnailKind, TrustLevel,
    TrustPresentation, VisualPresentation,
};

#[cfg(test)]
#[path = "tests/mod.rs"]
mod tests;
