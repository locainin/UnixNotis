use super::{build_popup_content, popup_accessible_label};
use crate::ui::support::popup_state;
use gtk::prelude::*;
use unixnotis_core::{Config, ImageData, NotificationView, PopupImagePlacement};
use unixnotis_ui::presentation::{BadgePresentation, NotificationPresentation, TrustLevel};

#[test]
fn popup_accessible_name_keeps_identity_and_message_context() {
    let mut view = view_model();

    assert_eq!(
        popup_accessible_label(&view, true),
        "Command-line notification. App label: Builder. Build finished"
    );

    view.title.clear();
    assert_eq!(
        popup_accessible_label(&view, true),
        "Command-line notification. App label: Builder"
    );
}

#[test]
fn conflict_accessible_name_includes_trust_claim_and_body() {
    let mut view = view_model();
    view.identity.primary_label = "Unknown application".to_string();
    view.identity.secondary_claim = Some("Claimed app: Example Chat".to_string());
    view.identity.badge = BadgePresentation::SuspiciousApplication;
    view.body = Some("Hey, did this go through?".to_string());
    view.trust.level = TrustLevel::Conflict;
    view.trust.short_label = Some("Suspicious".to_string());

    assert_eq!(
        popup_accessible_label(&view, true),
        "Unknown application. Suspicious. Claimed app: Example Chat. Build finished. \
         Hey, did this go through?"
    );
}

#[gtk::test]
fn popup_separates_application_identity_from_conversation_avatar() {
    let config = Config::parse("[popups]\navatar_size = 32\ntimestamp_visible = false")
        .expect("parse popup appearance");
    let mut state = popup_state("org.unixnotis.PopupAvatarGrid", config).0;
    let notification = conversation_notification();
    let view = NotificationPresentation::from_view_at(&notification, 1_000);

    let rendered = build_popup_content(&mut state, &notification, &view);

    let header_row = rendered
        .widget
        .child_at(0, 0)
        .and_downcast::<gtk::Box>()
        .expect("header row");
    let application_identity = header_row
        .first_child()
        .and_downcast::<gtk::Box>()
        .expect("header row should contain the application identity");
    let message_row = rendered
        .widget
        .child_at(0, 1)
        .and_downcast::<gtk::Box>()
        .expect("message row");
    let conversation_avatar = message_row
        .first_child()
        .and_downcast::<gtk::Box>()
        .expect("message row should contain the conversation avatar");
    let application_icon = application_identity
        .first_child()
        .and_downcast::<gtk::Image>()
        .expect("application identity slot should contain one image");
    let conversation_icon = conversation_avatar
        .first_child()
        .and_downcast::<gtk::Image>()
        .expect("conversation slot should contain one image");

    assert!(!application_icon.has_css_class("unixnotis-popup-conversation-avatar"));
    assert!(application_identity.has_css_class("unixnotis-popup-application-icon-slot"));
    assert!(conversation_icon.has_css_class("unixnotis-popup-conversation-avatar"));
    assert_eq!(conversation_icon.pixel_size(), 32);
    let trailing = header_row.last_child().expect("trailing controls");
    assert!(!trailing
        .first_child()
        .is_some_and(|c| c.has_css_class("unixnotis-popup-time")));
    state.config.popups = Config::parse("[popups]\navatar_size = 0")
        .expect("hide avatar")
        .popups;
    let compact = build_popup_content(&mut state, &notification, &view);
    assert!(compact
        .widget
        .child_at(0, 1)
        .expect("message row")
        .first_child()
        .expect("message")
        .has_css_class("unixnotis-popup-message"));
    assert!(compact
        .widget
        .child_at(0, 0)
        .expect("application row")
        .first_child()
        .expect("identity slot")
        .has_css_class("unixnotis-popup-application-icon-slot"));
    assert!(!conversation_avatar.has_css_class("unixnotis-identity-avatar"));
    assert!(message_row.last_child().is_some());
    assert!(header_row.has_css_class("unixnotis-popup-header-row"));
    assert!(message_row.has_css_class("unixnotis-popup-message-row"));
}

#[gtk::test]
fn popup_composition_settings_control_text_and_content_image_order() {
    let mut config =
        Config::parse("[popups]\nthumbnail_size = 38\ntext_spacing = 5\nimage_spacing = 11")
            .expect("custom sizing");
    config.popups.title_lines = 1;
    config.popups.body_lines = Some(2);
    config.popups.image_placement = PopupImagePlacement::AboveBody;
    let mut state = popup_state("org.unixnotis.PopupCompositionSettings", config).0;
    let mut notification = conversation_notification();
    notification.image.content_image = notification.image.sender_visual.clone();
    let view = NotificationPresentation::from_view_at(&notification, 1_000);

    let rendered = build_popup_content(&mut state, &notification, &view);
    let message_row = rendered
        .widget
        .child_at(0, 1)
        .and_downcast::<gtk::Box>()
        .expect("message row");
    let message = message_row
        .last_child()
        .and_downcast::<gtk::Box>()
        .expect("message column");
    let title = message
        .first_child()
        .and_downcast::<gtk::Label>()
        .expect("title before above-body image");
    let image = title
        .next_sibling()
        .and_downcast::<gtk::Image>()
        .expect("above-body image");
    let body = image
        .next_sibling()
        .and_downcast::<gtk::Label>()
        .expect("body after title");

    assert_eq!(image.pixel_size(), 38);
    assert_eq!(message.spacing(), 5);
    assert_eq!(message_row.spacing(), 11);
    assert!(image.has_css_class("unixnotis-popup-content-image"));
    assert_eq!(title.lines(), 1);
    assert_eq!(body.lines(), 2);
    assert!(rendered.has_image);
}

#[gtk::test]
fn hidden_content_image_setting_removes_only_the_popup_image() {
    let mut config = Config::default();
    config.popups.image_placement = PopupImagePlacement::Hidden;
    let mut state = popup_state("org.unixnotis.PopupHiddenContentImage", config).0;
    let mut notification = conversation_notification();
    notification.image.content_image = notification.image.sender_visual.clone();
    let view = NotificationPresentation::from_view_at(&notification, 1_000);

    let rendered = build_popup_content(&mut state, &notification, &view);

    assert!(!rendered.has_image);
    let row = rendered.widget.child_at(0, 1).expect("message row");
    assert!(row
        .first_child()
        .expect("avatar")
        .has_css_class("unixnotis-popup-conversation-avatar-slot"));
    let message = row.last_child().expect("message");
    assert!(message
        .last_child()
        .expect("body")
        .has_css_class("unixnotis-popup-body"));
}

#[gtk::test]
fn popup_kind_selects_default_body_lines_and_content_class() {
    let mut state = popup_state("org.unixnotis.PopupKindDefaults", Config::default()).0;
    let mut notification = conversation_notification();
    notification.image.sender_visual_role =
        unixnotis_core::NotificationVisualRole::ApplicationProvidedIcon;
    for (category, class, lines) in [
        ("im.received", "unixnotis-popup-communication-content", 5),
        ("device.added", "unixnotis-popup-utility-content", 4),
        ("media.player", "unixnotis-popup-utility-content", 4),
    ] {
        notification.category = category.into();
        let view = NotificationPresentation::from_view_at(&notification, 1_000);
        let rendered = build_popup_content(&mut state, &notification, &view);
        assert!(rendered.widget.has_css_class(class));
        // Sender branding never supplies the missing content image
        assert!(!rendered.has_image);
        let message = rendered
            .widget
            .child_at(0, 1)
            .expect("message row")
            .last_child()
            .expect("message");
        let body = message
            .last_child()
            .and_downcast::<gtk::Label>()
            .expect("body");
        assert_eq!(body.lines(), lines);
    }
}

fn view_model() -> NotificationPresentation {
    let mut notification = conversation_notification();
    notification.attribution =
        unixnotis_core::NotificationAttribution::relay("Builder", "relay", "relay:builder".into());
    notification.summary = "Build finished".into();
    notification.body.clear();
    NotificationPresentation::from_view_at(&notification, 1_000)
}

fn conversation_notification() -> NotificationView {
    let mut notification = crate::support::notification();
    notification.category = "im.received".into();
    notification.inline_reply_policy = unixnotis_core::InlineReplyPolicy::Deny;
    notification.image.sender_visual_role =
        unixnotis_core::NotificationVisualRole::ConversationAvatar;
    notification.image.sender_visual = ImageData {
        width: 1,
        height: 1,
        rowstride: 4,
        has_alpha: true,
        bits_per_sample: 8,
        channels: 4,
        data: vec![1, 2, 3, 255],
    };
    notification
}

#[path = "visual_matrix.rs"]
mod visual_matrix;

#[gtk::test]
fn custom_message_rows_bind_progress_and_respect_rule_overrides() {
    let config = Config::parse("[popups.layout]\nrows = [['summary','progress'],['image']]")
        .expect("layout");
    let mut state = popup_state("org.unixnotis.PopupCustomRows", config).0;
    let mut item = crate::support::notification();
    item.card.title_lines = Some(1);
    item.card.progress = Some(37);
    item.card.timestamp_visible = Some(false);
    let content = build_popup_content(
        &mut state,
        &item,
        &NotificationPresentation::from_view(&item),
    );
    let message = content
        .widget
        .child_at(0, 1)
        .expect("message row")
        .last_child()
        .expect("message");
    let row = message
        .first_child()
        .and_downcast::<gtk::Box>()
        .expect("custom row");
    assert!(
        row.next_sibling().is_none(),
        "empty image row and omitted body collapse"
    );
    assert_eq!(
        row.first_child()
            .and_downcast::<gtk::Label>()
            .expect("title")
            .lines(),
        1
    );
    let bar = row
        .last_child()
        .and_downcast::<gtk::ProgressBar>()
        .expect("progress");
    assert!((bar.fraction() - 0.37).abs() < f64::EPSILON);
    assert!(content.time.is_none());
    item.card.progress = Some(99);
    content.refresh(&item);
    assert!((bar.fraction() - 0.99).abs() < f64::EPSILON);
}
