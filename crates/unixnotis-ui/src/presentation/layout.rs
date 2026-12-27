//! Notification layout and visual slots

use super::identity::trust_level;
use super::{
    NotificationKind, ReplyPresentation, SenderVisualPresentation, ThumbnailKind,
    VisualPresentation,
};
use unixnotis_core::NotificationView;

impl NotificationKind {
    #[must_use]
    pub fn for_notification(notification: &NotificationView) -> Self {
        let reply = ReplyPresentation::from_view(notification, trust_level(notification));
        Self::classify(category_class(&notification.category), reply)
    }

    pub(super) fn classify(category_class: &str, reply: ReplyPresentation) -> Self {
        // A denied reply still indicates communication, even without a category
        if reply != ReplyPresentation::Hidden || communication_category_class(category_class) {
            Self::Communication
        } else if thumbnail_category(category_class)
            || ["video", "audio"]
                .iter()
                .any(|name| category_class.eq_ignore_ascii_case(name))
        {
            Self::Media
        } else {
            Self::Utility
        }
    }
}

pub(super) fn category_class(category: &str) -> &str {
    category.split('.').next().unwrap_or_default().trim()
}

fn thumbnail_category(category_class: &str) -> bool {
    ["image", "media", "photo"]
        .iter()
        .any(|candidate| category_class.eq_ignore_ascii_case(candidate))
}

fn communication_category_class(category_class: &str) -> bool {
    [
        "call",
        "email",
        "im",
        "presence",
        "chat",
        "message",
        "social",
        "voicemail",
    ]
    .iter()
    .any(|candidate| category_class.eq_ignore_ascii_case(candidate))
}

pub(super) fn thumbnail_kind(category: &str, content_image: bool) -> ThumbnailKind {
    if content_image || thumbnail_category(category) {
        ThumbnailKind::Content
    } else {
        ThumbnailKind::None
    }
}

pub(super) const fn visual_presentation(notification: &NotificationView) -> VisualPresentation {
    // The daemon has already materialized safe pixels; clients only select a slot
    let sender = if notification.image.sender_visual.data.is_empty() {
        SenderVisualPresentation::None
    } else {
        match notification.image.sender_visual_role {
            unixnotis_core::NotificationVisualRole::ConversationAvatar => {
                // Bounded sender pixels are conversation presentation, not application identity
                SenderVisualPresentation::ConversationAvatar
            }
            unixnotis_core::NotificationVisualRole::ApplicationProvidedIcon => {
                SenderVisualPresentation::ApplicationProvidedIcon
            }
            unixnotis_core::NotificationVisualRole::None
            | unixnotis_core::NotificationVisualRole::ContentImage => {
                SenderVisualPresentation::None
            }
        }
    };
    VisualPresentation {
        sender,
        content_image: !notification.image.content_image.data.is_empty(),
    }
}
