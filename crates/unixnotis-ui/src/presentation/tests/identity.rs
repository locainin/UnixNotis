use super::super::{
    BadgePresentation, NotificationKind, NotificationPresentation, ReplyPresentation,
    ThumbnailKind, TrustLevel,
};
use super::support::{action, notification};
use unixnotis_core::{
    AttributionReason, IdentityAssurance, InlineReplyPolicy, InteractionPolicies,
    NotificationAttribution,
};

#[test]
fn shared_model_downgrades_conflicts_and_denies_application_interaction() {
    let mut view = notification();
    view.attribution = NotificationAttribution::conflict(
        "Known application",
        "org.example.Known",
        AttributionReason::ExecutableMismatch,
        "sender executable differs",
        "conflict:known".to_string(),
    );
    view.actions.push(action("default", "Open"));

    let presentation = NotificationPresentation::from_view_at(&view, 1_000);

    assert_eq!(presentation.kind, NotificationKind::Utility);
    assert_eq!(presentation.trust.level, TrustLevel::Conflict);
    assert_eq!(
        presentation.identity.badge,
        BadgePresentation::SuspiciousApplication
    );
    assert_eq!(
        presentation.identity.secondary_claim.as_deref(),
        Some("Claimed app: Known application")
    );
    assert!(presentation.actions.primary.is_empty());
    assert!(presentation.actions.overflow.is_empty());
}

#[test]
fn trusted_relay_claim_never_becomes_the_primary_application_identity() {
    let mut view = notification();
    view.category = "im.received".to_string();
    view.attribution = NotificationAttribution::relay(
        "Example Chat",
        "Sent via /usr/bin/notify-send",
        "relay:notify-send:example-chat".to_string(),
    );
    view.image.badge_icon = "example-chat".to_string();

    let presentation = NotificationPresentation::from_view_at(&view, 1_000);

    assert_eq!(presentation.kind, NotificationKind::Communication);
    assert_eq!(presentation.trust.level, TrustLevel::Relay);
    assert!(presentation.trust.short_label.is_none());
    assert_eq!(
        presentation.trust.details_label.as_deref(),
        Some("Sent via /usr/bin/notify-send")
    );
    assert_eq!(presentation.trust.reply, ReplyPresentation::Hidden);
    assert_eq!(
        presentation.identity.primary_label,
        "Command-line notification"
    );
    assert_eq!(
        presentation.identity.secondary_claim.as_deref(),
        Some("App label: Example Chat")
    );
    assert_eq!(presentation.identity.badge, BadgePresentation::CommandLine);
    assert_eq!(presentation.media.thumbnail, ThumbnailKind::None);
}

#[test]
fn unknown_claim_is_primary_but_remains_unverified() {
    let mut view = notification();
    view.attribution = NotificationAttribution::unresolved(
        "Local helper",
        AttributionReason::NoDesktopCandidate,
        "Source: /tmp/local-helper",
        "unknown:local-helper".to_string(),
    );

    let presentation = NotificationPresentation::from_view_at(&view, 1_000);

    assert_eq!(presentation.trust.level, TrustLevel::Unresolved);
    assert_eq!(presentation.identity.primary_label, "Local helper");
    assert_eq!(
        presentation.identity.secondary_claim.as_deref(),
        Some("App identity could not be verified")
    );
    assert_eq!(
        presentation.trust.short_label.as_deref(),
        Some("Unverified")
    );
}

#[test]
fn local_process_ownership_does_not_equal_local_application_identity() {
    let mut unresolved = notification();
    unresolved.attribution = NotificationAttribution::unresolved(
        "Example Application",
        AttributionReason::MissingSenderEvidence,
        "application association unavailable",
        "unknown:example".to_string(),
    );
    unresolved.attribution.interactions = InteractionPolicies::OWNER_BOUND_DEFAULT;

    let unresolved_presentation = NotificationPresentation::from_view_at(&unresolved, 1_000);
    assert_eq!(unresolved_presentation.trust.level, TrustLevel::Unresolved);
    assert_eq!(
        unresolved_presentation.trust.short_label.as_deref(),
        Some("Unverified")
    );

    let mut associated = notification();
    associated.attribution = NotificationAttribution::associated(
        "Example Application",
        "Example Application",
        "org.example.Application",
        "example-application",
        IdentityAssurance::UserAssociated,
        InteractionPolicies::CONFIRM_ACTIONS,
        AttributionReason::ExactUserExecutable,
        "generic user association fixture",
        "associated:user:example".to_string(),
    );

    let associated_presentation = NotificationPresentation::from_view_at(&associated, 1_000);
    assert_eq!(
        associated_presentation.trust.level,
        TrustLevel::UserAssociated
    );
    assert_eq!(
        associated_presentation.trust.short_label.as_deref(),
        Some("Local app")
    );
}

#[test]
fn associated_identity_discloses_a_different_caller_label_only() {
    let mut view = notification();
    view.attribution = NotificationAttribution::associated(
        "Example Chat",
        "Caller alias",
        "org.example.Chat",
        "org.example.Chat",
        IdentityAssurance::SystemAssociated,
        InteractionPolicies::NATIVE_COMPATIBILITY,
        AttributionReason::ExactSystemExecutable,
        "protected executable association",
        "associated:system-app:org.example.Chat".to_string(),
    );

    let differing = NotificationPresentation::from_view_at(&view, 1_000);
    assert_eq!(
        differing.identity.secondary_claim.as_deref(),
        Some("App label: Caller alias"),
        "a differing protocol label must remain visible as untrusted metadata"
    );

    view.attribution.claimed_name = "example chat".to_string();
    let matching = NotificationPresentation::from_view_at(&view, 1_000);
    assert!(
        matching.identity.secondary_claim.is_none(),
        "case-only canonical label differences should not duplicate identity text"
    );
}

#[test]
fn empty_and_generic_claims_never_create_secondary_identity_copy() {
    for claim in ["", "Unknown application"] {
        let mut view = notification();
        view.attribution = NotificationAttribution::relay(
            claim,
            "Sent via /usr/bin/notify-send",
            format!("relay:notify-send:{claim}"),
        );

        assert!(
            NotificationPresentation::from_view_at(&view, 1_000)
                .identity
                .secondary_claim
                .is_none(),
            "claim={claim:?}"
        );
    }
}

#[test]
fn shared_model_keeps_user_association_unverified_and_noninteractive() {
    let mut view = notification();
    view.attribution = NotificationAttribution::recognized(
        "Local application",
        "Local application",
        "org.example.Local",
        "org.example.Local",
        AttributionReason::ExactUserExecutable,
        "user-local desktop association",
        "user:local".to_string(),
    );
    view.actions.push(action("default", "Open"));

    let presentation = NotificationPresentation::from_view_at(&view, 1_000);

    assert_eq!(presentation.trust.level, TrustLevel::UserAssociated);
    assert_eq!(presentation.trust.short_label.as_deref(), Some("Local app"));
    assert_eq!(presentation.trust.reply, ReplyPresentation::Hidden);
    assert!(presentation.actions.overflow.is_empty());
    assert_eq!(
        presentation.identity.badge,
        BadgePresentation::RecognizedApplication
    );
    assert!(presentation.actions.primary.is_empty());
}

#[test]
fn shared_model_requires_every_reply_authorization_condition() {
    let cases = [
        (false, false, InlineReplyPolicy::Deny, false),
        (false, false, InlineReplyPolicy::Allow, false),
        (false, true, InlineReplyPolicy::Deny, false),
        (true, false, InlineReplyPolicy::Allow, false),
        (false, true, InlineReplyPolicy::Allow, false),
        (true, true, InlineReplyPolicy::Deny, false),
        (true, true, InlineReplyPolicy::Allow, true),
    ];

    for (has_action, metadata_available, policy, expected_available) in cases {
        let mut view = notification();
        view.inline_reply.available = metadata_available;
        view.inline_reply_policy = policy;
        // A similarly named key must never request an inline editor
        view.actions.push(action("reply-later", "Reply later"));
        if has_action {
            view.actions.push(action("inline-reply", "Reply"));
        }

        let presentation = NotificationPresentation::from_view_at(&view, 1_000);
        let expected = if expected_available {
            ReplyPresentation::Available
        } else if has_action || metadata_available {
            ReplyPresentation::Unavailable
        } else {
            ReplyPresentation::Hidden
        };

        assert_eq!(
            presentation.trust.reply, expected,
            "has_action={has_action}, metadata_available={metadata_available}, policy={policy:?}"
        );
    }
}

#[test]
fn identical_long_names_do_not_repeat_the_app_label() {
    let mut view = notification();
    let name = "界".repeat(super::super::APP_LABEL_MAX_CHARS + 1);
    view.attribution.display_name.clone_from(&name);
    view.attribution.claimed_name = name;

    let identity = NotificationPresentation::from_view_at(&view, 1_000).identity;
    assert!(identity.primary_label.ends_with('…'));
    assert_eq!(identity.secondary_claim, None);
}

#[test]
fn conflicting_chat_sender_keeps_layout_but_loses_interaction() {
    let mut view = notification();
    view.category = "im.received".into();
    view.attribution = NotificationAttribution::conflict(
        "Example Chat",
        "org.example.Chat",
        AttributionReason::ExecutableMismatch,
        "sender executable differs",
        "conflict:example-chat".into(),
    );
    view.inline_reply.available = true;
    view.actions = vec![action("default", "Open"), action("inline-reply", "Reply")];
    let model = NotificationPresentation::from_view_at(&view, 1_000);
    assert_eq!(model.kind, NotificationKind::Communication);
    assert_eq!(model.trust.short_label.as_deref(), Some("Suspicious"));
    assert_eq!(model.trust.reply, ReplyPresentation::Unavailable);
    assert!(model.actions.primary.is_empty());
    assert!(model.actions.overflow.is_empty());
}
