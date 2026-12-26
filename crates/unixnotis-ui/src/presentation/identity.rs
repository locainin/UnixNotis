//! Application identity, trust and inline reply eligibility

use unixnotis_core::{AttributionStatus, IdentityAssurance, InlineReplyPolicy, NotificationView};

use super::{
    clamp_label_text, BadgePresentation, IdentityPresentation, ReplyPresentation, TrustLevel,
    TrustPresentation, APP_LABEL_MAX_CHARS,
};

impl TrustPresentation {
    #[must_use]
    pub fn for_notification(notification: &NotificationView) -> Self {
        let level = trust_level(notification);
        let short_label = match level {
            // Verified and relay primary labels already communicate their source clearly
            TrustLevel::Verified | TrustLevel::Relay => None,
            TrustLevel::SystemAssociated => Some("System associated".to_string()),
            TrustLevel::PortalAssociated => Some("Portal mediated".to_string()),
            TrustLevel::UserAssociated => Some("Local app".to_string()),
            TrustLevel::Unresolved => Some("Unverified".to_string()),
            TrustLevel::Conflict => Some("Suspicious".to_string()),
        };
        let details_label = nonempty_text(&notification.attribution.diagnostic_detail);
        Self {
            level,
            short_label,
            details_label,
            reply: ReplyPresentation::from_view(notification, level),
        }
    }
}

impl ReplyPresentation {
    pub(super) fn from_view(notification: &NotificationView, level: TrustLevel) -> Self {
        let has_reply_action = notification
            .actions
            .iter()
            .any(|action| action.key == "inline-reply");
        let has_reply_request = notification.inline_reply.available || has_reply_action;
        if has_reply_action
            && notification.inline_reply.available
            && notification.inline_reply_policy == InlineReplyPolicy::Allow
            && level == TrustLevel::Verified
        {
            Self::Available
        } else if has_reply_request {
            Self::Unavailable
        } else {
            Self::Hidden
        }
    }
}

pub(super) const fn trust_level(notification: &NotificationView) -> TrustLevel {
    match notification.attribution.assurance {
        IdentityAssurance::Authenticated => TrustLevel::Verified,
        IdentityAssurance::SystemAssociated => TrustLevel::SystemAssociated,
        IdentityAssurance::PortalAssociated => TrustLevel::PortalAssociated,
        IdentityAssurance::UserAssociated => TrustLevel::UserAssociated,
        IdentityAssurance::Unresolved => TrustLevel::Unresolved,
        IdentityAssurance::Conflict => TrustLevel::Conflict,
        IdentityAssurance::Relay => TrustLevel::Relay,
    }
}

pub(super) fn identity_presentation(
    notification: &NotificationView,
    level: TrustLevel,
) -> IdentityPresentation {
    let display_name = &notification.attribution.display_name;
    let raw_claim = &notification.attribution.claimed_name;
    let claimed_name = clamp_label_text(raw_claim, APP_LABEL_MAX_CHARS);
    let claim = visible_claim(&claimed_name);
    let (primary_label, secondary_claim) = match notification.attribution.status {
        AttributionStatus::Verified | AttributionStatus::Recognized => (
            clamp_label_text(display_name, APP_LABEL_MAX_CHARS).into_owned(),
            // Compare the original names so truncation cannot manufacture a difference
            claim
                .filter(|_| !raw_claim.trim().eq_ignore_ascii_case(display_name.trim()))
                .map(|claim| format!("App label: {claim}")),
        ),
        AttributionStatus::Relay => (
            "Command-line notification".to_string(),
            claim.map(|claim| format!("App label: {claim}")),
        ),
        AttributionStatus::Conflict => (
            "Unknown application".to_string(),
            claim.map(|claim| format!("Claimed app: {claim}")),
        ),
        AttributionStatus::Unresolved => {
            // A claim can help people recognize a message, but never supplies trusted branding
            (
                claim.unwrap_or("Unknown application").to_string(),
                claim.map(|_| "App identity could not be verified".to_string()),
            )
        }
    };
    let badge = match level {
        TrustLevel::Verified => BadgePresentation::AuthenticatedApplication,
        TrustLevel::SystemAssociated
        | TrustLevel::PortalAssociated
        | TrustLevel::UserAssociated => BadgePresentation::RecognizedApplication,
        TrustLevel::Unresolved => BadgePresentation::UnknownApplication,
        TrustLevel::Conflict => BadgePresentation::SuspiciousApplication,
        TrustLevel::Relay => BadgePresentation::CommandLine,
    };
    IdentityPresentation {
        primary_label,
        secondary_claim,
        badge,
    }
}

fn visible_claim(claim: &str) -> Option<&str> {
    let claim = claim.trim();
    (!claim.is_empty() && claim != "Unknown application").then_some(claim)
}

fn nonempty_text(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_string())
}
