use super::super::{NotificationKind, NotificationPresentation, ReplyPresentation, TrustLevel};
use super::support::{action, notification};
use unixnotis_core::{
    AttributionReason, IdentityAssurance, InlineReplyPolicy, InteractionPolicies,
    NotificationAttribution,
};

#[test]
fn native_association_keeps_card_activation_and_confirms_only_extra_buttons() {
    let mut view = notification();
    view.attribution = NotificationAttribution::associated(
        "Example Chat",
        "Example Chat",
        "org.example.Chat",
        "org.example.Chat",
        IdentityAssurance::SystemAssociated,
        InteractionPolicies::NATIVE_COMPATIBILITY,
        AttributionReason::ExactSystemExecutable,
        "protected executable association",
        "associated:system-app:org.example.Chat".to_string(),
    );
    view.inline_reply.available = true;
    view.inline_reply_policy = InlineReplyPolicy::Deny;
    view.actions = vec![
        action("default", "Open conversation"),
        action("archive", "Archive"),
        action("inline-reply", "Reply"),
    ];

    let presentation = NotificationPresentation::from_view_at(&view, 1_000);

    assert_eq!(presentation.trust.level, TrustLevel::SystemAssociated);
    assert_eq!(presentation.actions.default_key.as_deref(), Some("default"));
    assert_eq!(presentation.actions.primary.len(), 2);
    assert_eq!(presentation.actions.primary[0].key, "default");
    assert_eq!(presentation.actions.primary[1].key, "archive");
    assert_eq!(
        presentation.actions.primary[0].policy,
        unixnotis_core::ApplicationActionPolicy::Allow
    );
    assert_eq!(
        presentation.actions.primary[1].policy,
        unixnotis_core::ApplicationActionPolicy::Confirm
    );
    assert_eq!(presentation.trust.reply, ReplyPresentation::Unavailable);
}

#[test]
fn portal_association_exposes_confirmable_default_as_one_explicit_control() {
    let mut view = notification();
    view.attribution = NotificationAttribution::associated(
        "Example Portal App",
        "Example Portal App",
        "org.example.PortalApp",
        "org.example.PortalApp",
        IdentityAssurance::PortalAssociated,
        InteractionPolicies::CONFIRM_ACTIONS,
        AttributionReason::PortalAppIdAssociation,
        "portal app id without confinement provenance",
        "associated:portal-app:org.example.PortalApp".to_string(),
    );
    view.actions.push(action("default", ""));

    let blank = NotificationPresentation::from_view_at(&view, 1_000);
    assert!(blank.actions.default_key.is_none());
    assert_eq!(blank.actions.primary.len(), 1);
    assert_eq!(blank.actions.primary[0].key, "default");
    assert_eq!(blank.actions.primary[0].label, "Open notification");
    assert_eq!(
        blank.actions.primary[0].policy,
        unixnotis_core::ApplicationActionPolicy::Confirm
    );

    view.actions[0].label = "Open portal item".to_string();
    let labeled = NotificationPresentation::from_view_at(&view, 1_000);
    assert_eq!(labeled.actions.primary.len(), 1);
    assert_eq!(labeled.actions.primary[0].label, "Open portal item");

    view.actions.clear();
    let missing = NotificationPresentation::from_view_at(&view, 1_000);
    assert!(missing.actions.primary.is_empty());
}

#[test]
fn blank_default_action_keeps_card_activation_without_rendering_a_button() {
    let mut view = notification();
    view.actions = vec![action("default", "  ")];

    let presentation = NotificationPresentation::from_view_at(&view, 1_000);

    assert_eq!(presentation.actions.default_key.as_deref(), Some("default"));
    assert!(presentation.actions.primary.is_empty());
    assert!(presentation.actions.overflow.is_empty());
}

#[test]
fn unresolved_claim_has_no_application_actions_or_reply() {
    let mut view = notification();
    view.attribution = NotificationAttribution::unresolved(
        "Example Chat",
        AttributionReason::NoDesktopCandidate,
        "sender has no positive application association",
        "unresolved:random-script:example-chat".to_string(),
    );
    view.inline_reply.available = true;
    view.actions = vec![action("inline-reply", "Reply"), action("default", "Open")];

    let presentation = NotificationPresentation::from_view_at(&view, 1_000);

    assert_eq!(presentation.trust.level, TrustLevel::Unresolved);
    assert_eq!(presentation.trust.reply, ReplyPresentation::Unavailable);
    assert!(presentation.actions.default_key.is_none());
    assert!(presentation.actions.primary.is_empty());
    assert!(presentation.actions.overflow.is_empty());
}

#[test]
fn owner_bound_unresolved_sender_exposes_only_the_advertised_default_action() {
    let mut view = notification();
    view.attribution = NotificationAttribution::unresolved(
        "Example Application",
        AttributionReason::MissingSenderEvidence,
        "application identity unavailable",
        "unknown:example".to_string(),
    );
    view.attribution.interactions = InteractionPolicies::OWNER_BOUND_DEFAULT;
    view.inline_reply.available = true;
    view.actions = vec![
        action("inline-reply", "Reply"),
        action("default", "Open"),
        action("delete", "Delete"),
    ];

    let presentation = NotificationPresentation::from_view_at(&view, 1_000);

    assert_eq!(presentation.trust.level, TrustLevel::Unresolved);
    assert_eq!(presentation.actions.default_key.as_deref(), Some("default"));
    assert!(presentation.actions.primary.iter().any(|action| {
        action.key == "default"
            && action.label == "Open"
            && action.policy == unixnotis_core::ApplicationActionPolicy::Allow
    }));
    assert!(!presentation
        .actions
        .primary
        .iter()
        .any(|action| action.key == "delete"));
    assert_eq!(presentation.trust.reply, ReplyPresentation::Unavailable);
}

#[test]
fn owner_bound_blank_default_uses_card_activation_without_a_redundant_button() {
    let mut view = notification();
    view.attribution = NotificationAttribution::unresolved(
        "Example Application",
        AttributionReason::MissingSenderEvidence,
        "application identity unavailable",
        "unknown:example".to_string(),
    );
    view.attribution.interactions = InteractionPolicies::OWNER_BOUND_DEFAULT;
    view.actions = vec![action("default", "")];

    let presentation = NotificationPresentation::from_view_at(&view, 1_000);

    assert_eq!(presentation.actions.default_key.as_deref(), Some("default"));
    assert!(presentation.actions.primary.is_empty());
}

#[test]
fn blank_and_reply_actions_do_not_take_button_slots() {
    let mut view = notification();
    view.actions = [
        ("default", " "),
        ("open", "Open"),
        ("inline-reply", "Reply"),
        (" ", "Invalid"),
        ("mute", "Mute"),
        ("archive", "Archive"),
    ]
    .into_iter()
    .map(|(key, label)| action(key, label))
    .collect();

    let presentation = NotificationPresentation::from_view_at(&view, 1_000);

    assert_eq!(presentation.kind, NotificationKind::Communication);
    assert_eq!(presentation.trust.reply, ReplyPresentation::Unavailable);
    let actions = presentation.actions;
    assert_eq!(actions.default_key.as_deref(), Some("default"));
    assert_eq!(actions.primary.len(), 2);
    assert_eq!(actions.primary[0].key, "open");
    assert_eq!(actions.primary[1].key, "mute");
    assert_eq!(actions.overflow.len(), 1);
    assert_eq!(actions.overflow[0].key, "archive");
}

#[test]
fn primary_and_overflow_actions_keep_advertised_order() {
    let mut view = notification();
    view.actions = vec![
        action("default", "Open"),
        action("folder", "Open folder"),
        action("archive", "Archive"),
        action("mute", "Mute"),
    ];
    for category in ["", "im.received", "media.player"] {
        view.category = category.into();
        let actions = NotificationPresentation::from_view_at(&view, 1_000).actions;
        assert_eq!(actions.default_key.as_deref(), Some("default"));
        let keys = |buttons: Vec<super::super::ActionView>| {
            buttons
                .into_iter()
                .map(|button| button.key)
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(actions.primary), ["default", "folder"]);
        assert_eq!(keys(actions.overflow), ["archive", "mute"]);
    }
}

#[test]
fn repeated_default_keys_offer_one_confirmation_button() {
    let mut view = notification();
    view.attribution.interactions = InteractionPolicies::CONFIRM_ACTIONS;
    view.actions = vec![
        action("default", ""),
        action("default", "Open conversation"),
        action("default", "Open again"),
        action("mute", "Mute"),
    ];
    let actions = NotificationPresentation::from_view_at(&view, 1_000).actions;
    assert!(actions.default_key.is_none());
    assert_eq!(actions.primary[0].label, "Open conversation");
    assert_eq!(actions.primary[1].key, "mute");
    assert!(actions.overflow.is_empty());
}
