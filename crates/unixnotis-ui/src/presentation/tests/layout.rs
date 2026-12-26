use super::super::{NotificationKind, NotificationPresentation, ThumbnailKind, TrustLevel};
use super::support::{action, notification, pixel};
use unixnotis_core::{AttributionReason, NotificationAttribution};

#[test]
fn communication_layout_is_preserved_for_unverified_sender() {
    let mut view = notification();
    view.category = "im.received".to_string();
    view.attribution = NotificationAttribution::unresolved(
        "Local chat",
        AttributionReason::MissingSenderEvidence,
        "sender evidence unavailable",
        "unknown:local-chat".to_string(),
    );

    let presentation = NotificationPresentation::from_view_at(&view, 1_000);

    assert_eq!(
        presentation.kind,
        NotificationKind::Communication,
        "attribution uncertainty must not erase message semantics"
    );
    assert_eq!(presentation.trust.level, TrustLevel::Unresolved);
}

#[test]
fn reply_metadata_and_action_each_select_communication_layout() {
    let mut metadata = notification();
    metadata.inline_reply.available = true;
    assert_eq!(
        NotificationPresentation::from_view_at(&metadata, 1_000).kind,
        NotificationKind::Communication,
        "reply metadata should preserve message hierarchy without a category"
    );

    let mut with_action = notification();
    with_action.actions.push(action("inline-reply", "Reply"));
    assert_eq!(
        NotificationPresentation::from_view_at(&with_action, 1_000).kind,
        NotificationKind::Communication,
        "an explicit reply action should preserve message hierarchy"
    );
}

#[test]
fn media_category_selects_media_layout_without_image_content() {
    let mut view = notification();
    view.category = "media.player".to_string();

    assert_eq!(
        NotificationPresentation::from_view_at(&view, 1_000).kind,
        NotificationKind::Media,
        "media semantics must not depend on an optional thumbnail"
    );
}

#[test]
fn untrusted_non_media_notification_cannot_render_content_art() {
    let mut view = notification();
    view.attribution = NotificationAttribution::relay(
        "Example Chat",
        "Sent via /usr/bin/notify-send",
        "relay:notify-send:example-chat".to_string(),
    );

    assert_eq!(
        NotificationPresentation::from_view_at(&view, 1_000)
            .media
            .thumbnail,
        ThumbnailKind::None
    );

    view.category = "image.received".to_string();
    assert_eq!(
        NotificationPresentation::from_view_at(&view, 1_000)
            .media
            .thumbnail,
        ThumbnailKind::Content
    );
}

#[test]
fn media_category_or_pixel_data_can_select_content() {
    for (has_image_data, category) in [(false, "image.received"), (true, "")] {
        let mut view = notification();
        if has_image_data {
            view.image.content_image = pixel();
        }
        view.category = category.to_string();

        assert_eq!(
            NotificationPresentation::from_view_at(&view, 1_000)
                .media
                .thumbnail,
            ThumbnailKind::Content,
            "has_image_data={has_image_data}, category={category:?}"
        );
    }
}

#[test]
fn media_layout_and_thumbnail_use_the_same_category_class() {
    let mut view = notification();
    view.category = "  PhOtO .received".into();
    let presentation = NotificationPresentation::from_view_at(&view, 1_000);
    assert_eq!(presentation.kind, NotificationKind::Media);
    assert_eq!(presentation.media.thumbnail, ThumbnailKind::Content);
}

#[test]
fn standard_communication_category_classes_select_the_communication_layout() {
    for category in [
        "call.incoming",
        "email.arrived",
        "im.received",
        "presence.online",
    ] {
        let mut view = notification();
        view.category = category.to_string();
        assert_eq!(
            NotificationKind::for_notification(&view),
            NotificationKind::Communication,
            "{category} should use the communication layout"
        );
    }
}

#[test]
fn utility_categories_and_missing_categories_select_the_compact_layout() {
    for category in ["", "device.added", "network.connected", "transfer.complete"] {
        let mut view = notification();
        view.category = category.to_string();
        assert_eq!(
            NotificationKind::for_notification(&view),
            NotificationKind::Utility,
            "{category:?} should use the utility layout"
        );
    }
}

#[test]
fn matching_icon_names_do_not_replace_content_pixels() {
    let mut view = notification();
    view.attribution.badge_icon = "example".into();
    view.image.badge_icon = "example".into();
    for (width, height) in [(0, 0), (64, 64), (96, 72), (128, 128), (129, 129)] {
        view.image.content_image = unixnotis_core::ImageData {
            width,
            height,
            data: vec![0; usize::try_from(width * height * 4).expect("positive fixture size")],
            ..Default::default()
        };
        let expected = if width > 0 {
            ThumbnailKind::Content
        } else {
            ThumbnailKind::None
        };
        assert_eq!(
            NotificationPresentation::from_view_at(&view, 1_000)
                .media
                .thumbnail,
            expected
        );
    }
}
