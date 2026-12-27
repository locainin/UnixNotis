//! Derivation of one shared notification presentation snapshot

use std::time::{SystemTime, UNIX_EPOCH};

use unixnotis_core::{NotificationView, PopupAdmissionView, PopupDeliveryStage, Urgency};

use super::actions::visible_actions;
use super::identity::identity_presentation;
use super::layout::{category_class, thumbnail_kind, visual_presentation};
use super::{
    clamp_label_text, has_visible_text, ActionPresentation, IdentityPresentation,
    MediaPresentation, NotificationKind, TrustPresentation, VisualPresentation,
    BODY_LABEL_MAX_CHARS, SUMMARY_LABEL_MAX_CHARS,
};

/// Complete non-GTK notification presentation shared by popup and panel adapters
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationPresentation {
    pub kind: NotificationKind,
    pub trust: TrustPresentation,
    pub identity: IdentityPresentation,
    pub title: String,
    pub body: Option<String>,
    pub timestamp: String,
    pub popup_status: Option<String>,
    pub media: MediaPresentation,
    /// Sender and content visual roles shared by every GTK adapter
    pub visuals: VisualPresentation,
    pub actions: ActionPresentation,
    pub critical: bool,
}

impl NotificationPresentation {
    #[must_use]
    pub fn from_view(notification: &NotificationView) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| {
                i64::try_from(duration.as_secs()).unwrap_or(i64::MAX)
            });
        Self::from_view_at(notification, now)
    }

    #[must_use]
    pub fn from_view_at(notification: &NotificationView, now: i64) -> Self {
        let trust = TrustPresentation::for_notification(notification);
        let category = category_class(&notification.category);
        let kind = NotificationKind::classify(category, trust.reply);
        let visuals = visual_presentation(notification);
        let identity = identity_presentation(notification, trust.level);

        Self {
            kind,
            trust,
            identity,
            title: clamp_label_text(&notification.summary, SUMMARY_LABEL_MAX_CHARS).into_owned(),
            body: has_visible_text(&notification.body)
                .then(|| clamp_label_text(&notification.body, BODY_LABEL_MAX_CHARS).into_owned()),
            timestamp: relative_time_label(notification.received_at_unix_seconds, now),
            popup_status: popup_status(notification),
            media: MediaPresentation {
                thumbnail: thumbnail_kind(category, visuals.content_image),
            },
            visuals,
            actions: visible_actions(notification, kind),
            critical: notification.urgency == Urgency::Critical as u8,
        }
    }
}

fn popup_status(notification: &NotificationView) -> Option<String> {
    let decision = &notification.popup_decision;
    if decision.decided_at_unix_ms <= 0 {
        return None;
    }
    // The committed suppression reason takes precedence over later delivery failures
    let reason = match decision.admission_at_commit {
        PopupAdmissionView::Rule => "matched a notification rule",
        PopupAdmissionView::Dnd => "Do Not Disturb was enabled",
        PopupAdmissionView::Inhibitor => "notifications were inhibited",
        PopupAdmissionView::RendererDisabled => "popups are disabled",
        PopupAdmissionView::RendererUnavailable
            if decision.delivery_stage != PopupDeliveryStage::Visible =>
        {
            "popup renderer was unavailable"
        }
        PopupAdmissionView::Show if decision.delivery_stage == PopupDeliveryStage::FanoutFailed => {
            "live notification delivery failed"
        }
        PopupAdmissionView::RendererUnavailable | PopupAdmissionView::Show => return None,
    };
    Some(format!("Popup not shown — {reason}"))
}

fn relative_time_label(received_at: i64, now: i64) -> String {
    if received_at <= 0 {
        return "now".to_string();
    }
    let age = now.saturating_sub(received_at).max(0);
    match age {
        0..=59 => "now".to_string(),
        60..=3_599 => format!("{}m", age / 60),
        3_600..=86_399 => format!("{}h", age / 3_600),
        _ => format!("{}d", age / 86_400),
    }
}

/// Plain cards can refresh their text without rebinding actions, identity or media
#[must_use]
pub fn reusable_content(old: &NotificationView, next: &NotificationView) -> bool {
    old.actions.is_empty()
        && next.actions.is_empty()
        && !old.inline_reply.available
        && !next.inline_reply.available
        && old.inline_reply_policy == next.inline_reply_policy
        && old.attribution == next.attribution
        && old.app_name == next.app_name
        && old.category == next.category
        && old.urgency == next.urgency
        && has_visible_text(&old.summary) == has_visible_text(&next.summary)
        && has_visible_text(&old.body) == has_visible_text(&next.body)
        && old.card.progress.is_some() == next.card.progress.is_some()
        && next.card
            == unixnotis_core::NotificationCard {
                progress: next.card.progress,
                ..old.card.clone()
            }
        && old.image == next.image
}
