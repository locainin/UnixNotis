use super::{
    build_application_identity, build_body_label, build_close_button, build_conversation_avatar,
    build_identity_header, build_reply_note, build_secondary_claim, build_title_label,
    build_urgency_badge,
};
use gtk::prelude::*;
use unixnotis_core::{ImageData, NotificationAttribution};

use crate::ui::entry::support::notification;
use crate::ui::support::popup_state;
use unixnotis_core::Config;
use unixnotis_ui::presentation::{NotificationPresentation, ReplyPresentation};

#[gtk::test]
fn popup_critical_badge_uses_shared_hook_and_visibility() {
    let critical = build_urgency_badge(true);
    let normal = build_urgency_badge(false);

    assert!(critical.has_css_class(unixnotis_core::hooks::urgency::BADGE));
    assert_eq!(critical.text().as_str(), "!");
    assert_eq!(
        critical.tooltip_text().as_deref(),
        Some("Critical notification")
    );
    assert!(critical.get_visible());
    assert!(!normal.get_visible());
}

#[gtk::test]
fn title_and_body_builders_keep_text_classes_and_line_limits() {
    let mut view = view_model();

    let title = build_title_label(&view, 2).expect("visible title");
    let body = build_body_label(&view, 5).expect("visible body");

    assert_eq!(title.text().as_str(), "Primary title");
    assert!(title.has_css_class("unixnotis-popup-summary"));
    assert_eq!(title.lines(), 2);
    assert_eq!(body.text().as_str(), "Supporting body");
    assert!(body.has_css_class("unixnotis-popup-body"));
    assert_eq!(body.lines(), 5);

    view.title.clear();
    view.body = None;
    assert!(build_title_label(&view, 2).is_none());
    assert!(build_body_label(&view, 3).is_none());
}

#[gtk::test]
fn secondary_claim_stays_on_one_compact_metadata_line() {
    let mut view = view_model();
    view.identity.secondary_claim = Some("Claimed app: Example Chat".to_string());

    let claim = build_secondary_claim(&view).expect("secondary claim");

    assert_eq!(claim.text().as_str(), "Claimed app: Example Chat");
    assert!(claim.is_single_line_mode());
    assert_eq!(claim.ellipsize(), gtk::pango::EllipsizeMode::End);
    assert!(!claim.wraps());
}

#[gtk::test]
fn reply_note_exists_only_when_the_policy_explanation_is_needed() {
    let mut view = view_model();
    assert!(build_reply_note(&view).is_none());

    view.trust.reply = ReplyPresentation::Unavailable;
    let note = build_reply_note(&view).expect("reply unavailable note");

    assert_eq!(note.text().as_str(), "Reply unavailable");
    assert!(note.has_css_class("unixnotis-popup-footer-note"));
}

#[gtk::test]
fn close_button_and_identity_header_keep_their_interaction_contracts() {
    let close = build_close_button();
    let mut view = view_model();
    view.identity.secondary_claim = Some("App identity could not be verified".to_string());
    let header = build_identity_header(&view, true);

    assert!(close.has_css_class("unixnotis-popup-close"));
    assert_eq!(
        close.tooltip_text().as_deref(),
        Some("Dismiss notification")
    );
    assert!(header.identity.hexpands());
    assert_eq!(header.trailing.width_request(), 42);
    assert_eq!(header.trailing.height_request(), -1);
    assert_eq!(header.trailing.margin_end(), 30);
    assert_eq!(header.trailing.orientation(), gtk::Orientation::Vertical);
    assert!(header
        .trailing
        .first_child()
        .is_some_and(|child| child.has_css_class("unixnotis-popup-time")));
    assert!(header
        .trailing
        .last_child()
        .is_some_and(|child| { child.has_css_class(unixnotis_core::hooks::urgency::BADGE) }));
    assert!(header
        .identity
        .last_child()
        .is_some_and(|child| child.has_css_class("unixnotis-popup-secondary-claim")));
}

#[gtk::test]
fn application_identity_scales_the_symbolic_glyph_inside_its_fixed_slot() {
    let config = Config::default();
    let mut state = popup_state("org.unixnotis.PopupAvatarSizing", config).0;
    let mut notification = notification();
    notification.attribution = NotificationAttribution::relay(
        "Example Chat",
        "Sent via /usr/bin/notify-send",
        "relay:notify-send:example-chat".to_string(),
    );
    let view = NotificationPresentation::from_view_at(&notification, 1_000);

    let avatar = build_application_identity(&mut state, &notification, &view, 36);
    let icon = avatar
        .first_child()
        .and_downcast::<gtk::Image>()
        .expect("avatar should contain one image");

    assert_eq!(avatar.width_request(), 36);
    assert_eq!(avatar.height_request(), 36);
    assert_eq!(icon.pixel_size(), 22);
    assert!(icon.hexpands());
    assert!(icon.vexpands());
}

#[gtk::test]
fn conversation_avatar_renders_from_bounded_message_pixels() {
    let mut notification = notification();
    notification.inline_reply.available = true;
    notification.image.sender_visual_role =
        unixnotis_core::NotificationVisualRole::ConversationAvatar;
    notification.image.sender_visual = unixnotis_core::ImageData {
        width: 1,
        height: 1,
        rowstride: 4,
        has_alpha: true,
        bits_per_sample: 8,
        channels: 4,
        data: vec![1, 2, 3, 255],
    };
    let view = NotificationPresentation::from_view_at(&notification, 1_000);

    let avatar = build_conversation_avatar(&notification, &view, 36)
        .expect("conversation avatar should be available");
    let icon = avatar
        .first_child()
        .and_downcast::<gtk::Image>()
        .expect("avatar should contain one image");

    assert_eq!(icon.pixel_size(), 36);
    assert!(icon.has_css_class("unixnotis-popup-conversation-avatar"));
}

#[gtk::test]
fn conversation_avatar_aspect_ratios_keep_the_fixed_lead_slot() {
    for (width, height, rowstride, data) in [
        (1, 1, 4, vec![1, 2, 3, 255]),
        (1, 3, 4, [1, 2, 3, 255].repeat(3)),
        (3, 1, 12, [1, 2, 3, 255].repeat(3)),
    ] {
        let mut notification = notification();
        notification.image.sender_visual_role =
            unixnotis_core::NotificationVisualRole::ConversationAvatar;
        notification.image.sender_visual = ImageData {
            width,
            height,
            rowstride,
            has_alpha: true,
            bits_per_sample: 8,
            channels: 4,
            data,
        };
        let view = NotificationPresentation::from_view_at(&notification, 1_000);
        let avatar = build_conversation_avatar(&notification, &view, 36)
            .expect("valid bounded avatar should build");
        let icon = avatar
            .first_child()
            .and_downcast::<gtk::Image>()
            .expect("avatar slot should contain the image");

        assert_eq!(avatar.width_request(), 36);
        assert_eq!(avatar.height_request(), 36);
        assert_eq!(icon.pixel_size(), 36);
    }
}

#[gtk::test]
fn decorative_application_visual_does_not_replace_the_identity_badge() {
    let config = Config::default();
    let mut state = popup_state("org.unixnotis.PopupDecorativeVisual", config).0;
    let mut notification = notification();
    notification.image.sender_visual_role =
        unixnotis_core::NotificationVisualRole::ApplicationProvidedIcon;
    notification.image.sender_visual = unixnotis_core::ImageData {
        width: 1,
        height: 1,
        rowstride: 4,
        has_alpha: true,
        bits_per_sample: 8,
        channels: 4,
        data: vec![255, 1, 1, 255],
    };
    let view = NotificationPresentation::from_view_at(&notification, 1_000);

    let avatar = build_application_identity(&mut state, &notification, &view, 36);
    let icon = avatar
        .first_child()
        .and_downcast::<gtk::Image>()
        .expect("identity slot should contain an image");

    assert!(!icon.has_css_class("unixnotis-popup-application-visual"));
    assert!(!icon.has_css_class("unixnotis-popup-conversation-avatar"));
    assert_eq!(icon.pixel_size(), 22);
}

fn view_model() -> NotificationPresentation {
    NotificationPresentation::from_view_at(&notification(), 1_000)
}
