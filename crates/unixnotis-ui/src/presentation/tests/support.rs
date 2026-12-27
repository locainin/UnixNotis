use unixnotis_core::{
    Action, AttributionReason, ImageData, InlineReply, InlineReplyPolicy, NotificationAttribution,
    NotificationImage, NotificationView,
};

pub(super) fn notification() -> NotificationView {
    NotificationView {
        id: 7,
        generation: 11,
        app_name: "Example".to_string(),
        attribution: NotificationAttribution::verified(
            "Example",
            "Example",
            "org.example.App",
            "example-app",
            AttributionReason::ExactSystemExecutable,
            "exact system executable",
            "system-app:org.example.App".to_string(),
        ),
        summary: "New message".to_string(),
        body: "Are you coming?".to_string(),
        actions: Vec::new(),
        inline_reply: InlineReply::default(),
        inline_reply_policy: InlineReplyPolicy::Allow,
        urgency: 1,
        category: String::new(),
        is_transient: false,
        received_at_unix_seconds: 1_000,
        image: NotificationImage::default(),
        card: unixnotis_core::NotificationCard::default(),
        popup_decision: unixnotis_core::PopupDecisionRecord::default(),
        popup_hide_after_ms: 0,
    }
}

pub(super) fn action(key: &str, label: &str) -> Action {
    Action {
        key: key.into(),
        label: label.into(),
    }
}

pub(super) fn pixel() -> ImageData {
    ImageData {
        width: 1,
        height: 1,
        rowstride: 4,
        channels: 4,
        bits_per_sample: 8,
        data: vec![1, 2, 3, 255],
        ..ImageData::default()
    }
}
