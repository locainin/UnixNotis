//! Notification data model and image hint parsing

// Keep the public model surface small by splitting large helpers into files.
mod attribution;
mod diagnostics;
mod image;
mod interaction;
mod notification;
mod reply;
mod types;

// Re-export the public surface so callers continue to import from unixnotis_core::model.
pub use attribution::{
    AttributionReason, AttributionStatus, IdentityAssurance, NotificationAttribution,
};
pub use diagnostics::{
    AttributionDiagnostics, CommandLineQualityView, LaunchAuthorityView, LaunchVerificationView,
    RecordTrust,
};
pub use image::{ImageData, NotificationImage, NotificationVisualRole};
pub use interaction::{ApplicationActionPolicy, InlineReplyPolicy, InteractionPolicies};
pub use notification::{Notification, NotificationCard, NotificationKey, NotificationView};
pub use reply::InlineReply;
pub use types::{Action, Urgency};
