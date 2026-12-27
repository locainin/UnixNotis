use super::super::{
    BadgePresentation, NotificationKind, NotificationPresentation, ReplyPresentation,
    ThumbnailKind, TrustLevel,
};
use super::support::{action, notification};
use unixnotis_core::{
    AttributionStatus, IdentityAssurance, ImageData, InlineReplyPolicy, InteractionPolicies,
    Urgency,
};

#[test]
fn shared_model_keeps_verified_communication_content_and_actions_consistent() {
    let mut view = notification();
    view.category = "im.received".to_string();
    view.inline_reply.available = true;
    view.actions = vec![action("inline-reply", "Reply"), action("default", "Open")];
    view.image.content_image = ImageData {
        width: 64,
        height: 64,
        data: vec![0; 64 * 64 * 4],
        ..ImageData::default()
    };

    let presentation = NotificationPresentation::from_view_at(&view, 1_120);

    assert_eq!(presentation.kind, NotificationKind::Communication);
    assert_eq!(presentation.trust.level, TrustLevel::Verified);
    assert!(presentation.trust.short_label.is_none());
    assert_eq!(presentation.trust.reply, ReplyPresentation::Available);
    assert_eq!(
        presentation.identity.badge,
        BadgePresentation::AuthenticatedApplication
    );
    assert_eq!(presentation.media.thumbnail, ThumbnailKind::Content);
    assert_eq!(presentation.actions.primary.len(), 1);
    assert_eq!(presentation.actions.primary[0].key, "default");
    assert!(presentation.actions.overflow.is_empty());
    assert_eq!(presentation.actions.default_key.as_deref(), Some("default"));
    assert_eq!(presentation.timestamp, "2m");
}

#[test]
fn popup_status_uses_the_committed_reason_instead_of_current_state() {
    let mut view = notification();
    view.popup_decision = unixnotis_core::PopupDecisionRecord {
        admission_at_commit: unixnotis_core::PopupAdmissionView::RendererDisabled,
        renderer_process_running_at_commit: true,
        renderer_ready_at_commit: true,
        renderer_health_revision_at_commit: 0,
        max_visible_at_commit: 0,
        decided_at_unix_ms: 1_000,
        delivery_stage: unixnotis_core::PopupDeliveryStage::Suppressed,
        popup_hide_after_ms: 0,
    };

    assert_eq!(
        NotificationPresentation::from_view_at(&view, 1_000)
            .popup_status
            .as_deref(),
        Some("Popup not shown — popups are disabled")
    );
}

#[test]
fn popup_status_distinguishes_renderer_recovery_and_delivery_failure() {
    for (stage, admission, expected) in [
        (
            unixnotis_core::PopupDeliveryStage::Visible,
            unixnotis_core::PopupAdmissionView::RendererUnavailable,
            None,
        ),
        (
            unixnotis_core::PopupDeliveryStage::RendererFetched,
            unixnotis_core::PopupAdmissionView::RendererUnavailable,
            Some("Popup not shown — popup renderer was unavailable"),
        ),
        (
            unixnotis_core::PopupDeliveryStage::FanoutFailed,
            unixnotis_core::PopupAdmissionView::Show,
            Some("Popup not shown — live notification delivery failed"),
        ),
        (
            unixnotis_core::PopupDeliveryStage::Visible,
            unixnotis_core::PopupAdmissionView::Show,
            None,
        ),
    ] {
        let mut view = notification();
        view.popup_decision = unixnotis_core::PopupDecisionRecord {
            admission_at_commit: admission,
            decided_at_unix_ms: 1_000,
            delivery_stage: stage,
            ..unixnotis_core::PopupDecisionRecord::default()
        };

        assert_eq!(
            NotificationPresentation::from_view_at(&view, 1_000)
                .popup_status
                .as_deref(),
            expected,
            "stage={stage:?}, admission={admission:?}"
        );
    }
}

#[test]
fn suppression_reason_survives_a_later_fanout_failure() {
    for (admission, expected) in [
        (
            unixnotis_core::PopupAdmissionView::Dnd,
            "Popup not shown — Do Not Disturb was enabled",
        ),
        (
            unixnotis_core::PopupAdmissionView::Rule,
            "Popup not shown — matched a notification rule",
        ),
        (
            unixnotis_core::PopupAdmissionView::Inhibitor,
            "Popup not shown — notifications were inhibited",
        ),
    ] {
        let mut view = notification();
        view.popup_decision = unixnotis_core::PopupDecisionRecord {
            admission_at_commit: admission,
            decided_at_unix_ms: 1_000,
            delivery_stage: unixnotis_core::PopupDeliveryStage::FanoutFailed,
            ..unixnotis_core::PopupDecisionRecord::default()
        };

        assert_eq!(
            NotificationPresentation::from_view_at(&view, 1_000)
                .popup_status
                .as_deref(),
            Some(expected),
            "the arrival decision must outrank later delivery state"
        );
    }
}

#[test]
fn shared_model_requires_verified_identity_and_exact_critical_urgency() {
    let mut view = notification();
    view.inline_reply.available = true;
    view.actions.push(action("inline-reply", "Reply"));

    view.attribution.status = AttributionStatus::Recognized;
    view.attribution.assurance = IdentityAssurance::SystemAssociated;
    view.attribution.interactions = InteractionPolicies::NATIVE_COMPATIBILITY;
    view.inline_reply_policy = InlineReplyPolicy::Deny;
    let unverified = NotificationPresentation::from_view_at(&view, 1_000);
    assert_eq!(unverified.trust.reply, ReplyPresentation::Unavailable);
    assert!(!unverified.critical);

    view.attribution.status = AttributionStatus::Verified;
    view.attribution.assurance = IdentityAssurance::Authenticated;
    view.attribution.interactions = InteractionPolicies::AUTHENTICATED;
    view.inline_reply_policy = InlineReplyPolicy::Allow;
    view.urgency = Urgency::Critical as u8;
    let critical = NotificationPresentation::from_view_at(&view, 1_000);
    assert_eq!(critical.trust.reply, ReplyPresentation::Available);
    assert!(critical.critical);

    view.urgency = (Urgency::Critical as u8).saturating_add(1);
    assert!(!NotificationPresentation::from_view_at(&view, 1_000).critical);
}

#[test]
fn relative_time_handles_missing_and_future_timestamps() {
    let mut view = notification();
    for (received, now, expected) in [
        (1_000, 1_030, "now"),
        (1_000, 1_120, "2m"),
        (1_000, 8_200, "2h"),
        (1_000, 173_800, "2d"),
        (0, 173_800, "now"),
        (200_000, 173_800, "now"),
    ] {
        view.received_at_unix_seconds = received;
        assert_eq!(
            NotificationPresentation::from_view_at(&view, now).timestamp,
            expected
        );
    }
}
