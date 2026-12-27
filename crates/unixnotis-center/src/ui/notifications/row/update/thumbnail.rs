//! Thumbnail source decisions for notification rows

use unixnotis_ui::presentation::{
    NotificationPresentation, SenderVisualPresentation, ThumbnailKind,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PanelLeadVisual {
    ConversationAvatar,
    ContentImage,
    DecorativeSenderVisual,
    None,
}

pub(super) fn has_content_thumbnail(presentation: &NotificationPresentation) -> bool {
    // Content thumbnails are already classified by the shared presentation layer
    presentation.media.thumbnail == ThumbnailKind::Content
}

pub(super) const fn has_conversation_avatar(presentation: &NotificationPresentation) -> bool {
    // Conversation photos may occupy the large sender-visual slot
    matches!(
        presentation.visuals.sender,
        SenderVisualPresentation::ConversationAvatar
    )
}

pub(super) const fn has_sender_visual(presentation: &NotificationPresentation) -> bool {
    // Other sender visuals stay decorative and never replace the trusted badge
    matches!(
        presentation.visuals.sender,
        SenderVisualPresentation::ApplicationProvidedIcon
    )
}

pub(super) fn panel_lead_visual(
    presentation: &NotificationPresentation,
    show_avatars: bool,
    show_thumbnails: bool,
) -> PanelLeadVisual {
    // Conversation identity always wins the single master-style lead slot
    if show_avatars && has_conversation_avatar(presentation) {
        return PanelLeadVisual::ConversationAvatar;
    }
    // Content images are optional and come after a conversation avatar
    if show_thumbnails && has_content_thumbnail(presentation) {
        return PanelLeadVisual::ContentImage;
    }
    // Decorative sender art is lower priority than message content
    if show_thumbnails && has_sender_visual(presentation) {
        return PanelLeadVisual::DecorativeSenderVisual;
    }
    PanelLeadVisual::None
}

pub(super) fn update_thumbnail(
    row: &super::super::state::NotificationRowWidgets,
    item: &std::rc::Rc<unixnotis_core::NotificationView>,
    view: &NotificationPresentation,
    presentation: &crate::ui::notifications::item::RowPresentation,
) -> bool {
    use gtk::prelude::*;
    use unixnotis_core::hooks::panel_card::{CONTENT_IMAGE, SENDER_VISUAL};
    use unixnotis_ui::icons::image_texture;
    use PanelLeadVisual::{ContentImage, ConversationAvatar, DecorativeSenderVisual};

    let mut role = panel_lead_visual(view, presentation.show_avatar, presentation.show_thumbnail);
    // A malformed avatar may still have a usable, separately validated content image
    if role == ConversationAvatar
        && item.image.sender_visual.texture_stride().is_none()
        && presentation.show_thumbnail
        && has_content_thumbnail(view)
    {
        role = ContentImage;
    }
    let image = &row.thumbnail;
    // Most notifications carry no image. Avoid touching GTK for an already empty lane
    let previous = row.thumbnail_source.take();
    if role == PanelLeadVisual::None && image.paintable().is_none() {
        return false;
    }
    let class = match role {
        ContentImage => Some(CONTENT_IMAGE),
        DecorativeSenderVisual => Some(SENDER_VISUAL),
        _ => None,
    };
    let pixels = match role {
        ContentImage => Some(&item.image.content_image),
        ConversationAvatar | DecorativeSenderVisual => Some(&item.image.sender_visual),
        PanelLeadVisual::None => None,
    };
    let previous = previous.upgrade();
    if let Some(pixels) = pixels {
        let same = previous
            .as_deref()
            .is_some_and(|old| old.image == item.image)
            && image.has_css_class(CONTENT_IMAGE) == (class == Some(CONTENT_IMAGE))
            && image.has_css_class(SENDER_VISUAL) == (class == Some(SENDER_VISUAL));
        if !same {
            let texture = image_texture(pixels);
            image.set_paintable(texture.as_ref());
        }
    } else if previous.is_some() || image.paintable().is_some() {
        image.clear();
    }
    let visible = role != PanelLeadVisual::None && image.paintable().is_some();
    for name in [CONTENT_IMAGE, SENDER_VISUAL] {
        if visible && class == Some(name) {
            image.add_css_class(name);
        } else {
            image.remove_css_class(name);
        }
    }
    if visible {
        row.thumbnail_source.replace(std::rc::Rc::downgrade(item));
        let layout = presentation.layout;
        let size = i32::from(if role == ConversationAvatar {
            layout.avatar_size
        } else {
            layout.thumbnail_size
        });
        image.set_pixel_size(size);
        image.set_size_request(size, size);
    }
    visible
}
