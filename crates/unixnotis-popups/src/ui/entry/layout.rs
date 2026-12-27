//! Shared three-column popup composition

use gtk::prelude::*;
use unixnotis_core::{NotificationView, PopupConfig, PopupImagePlacement};

use super::widgets::{
    build_application_identity, build_body_label, build_conversation_avatar, build_identity_header,
    build_reply_note, build_title_label,
};
use crate::ui::UiState;
use unixnotis_ui::presentation::{NotificationKind, NotificationPresentation, ThumbnailKind};

const POPUP_APPLICATION_ICON_SIZE: i32 = 24;

pub(super) struct RenderedPopup {
    pub(super) widget: gtk::Grid,
    pub(super) has_image: bool,
}

pub(super) fn build_popup_content(
    state: &mut UiState,
    notification: &NotificationView,
    view: &NotificationPresentation,
) -> RenderedPopup {
    // Media uses the compact utility layout while retaining its own card class
    let (class, default_lines) = match view.kind {
        NotificationKind::Communication => ("unixnotis-popup-communication-content", 5),
        NotificationKind::Utility | NotificationKind::Media => {
            ("unixnotis-popup-utility-content", 4)
        }
    };
    let grid = gtk::Grid::new();
    grid.add_css_class(class);
    grid.add_css_class("unixnotis-popup-content-grid");
    grid.set_column_spacing(8);
    grid.set_row_spacing(4);
    grid.set_hexpand(true);
    grid.set_accessible_role(gtk::AccessibleRole::Group);
    let accessible_label = popup_accessible_label(view);
    grid.update_property(&[gtk::accessible::Property::Label(&accessible_label)]);

    // The header row owns application identity and trust context independently
    let header_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header_row.add_css_class("unixnotis-popup-header-row");
    header_row.set_hexpand(true);
    let application_identity =
        build_application_identity(state, notification, view, POPUP_APPLICATION_ICON_SIZE);
    let header = build_identity_header(view, state.config.popups.timestamp_visible);
    header_row.append(&application_identity);
    header_row.append(&header.identity);
    header_row.append(&header.trailing);
    grid.attach(&header_row, 0, 0, 3, 1);

    // Message content is a separate row so the avatar never sizes the app header
    let (message, has_image) =
        build_message(&state.config.popups, notification, view, default_lines);
    let message_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    message_row.add_css_class("unixnotis-popup-message-row");
    message_row.set_hexpand(true);
    // Conversation pixels belong beside the message, not below its body as a thumbnail
    if let Some(conversation_avatar) = build_conversation_avatar(
        notification,
        view,
        i32::from(state.config.popups.avatar_size),
    ) {
        message_row.append(&conversation_avatar);
    }
    message_row.append(&message);
    grid.attach(&message_row, 0, 1, 3, 1);

    RenderedPopup {
        widget: grid,
        has_image,
    }
}

fn build_message(
    config: &PopupConfig,
    notification: &NotificationView,
    view: &NotificationPresentation,
    default_lines: i32,
) -> (gtk::Box, bool) {
    let message = gtk::Box::new(gtk::Orientation::Vertical, 2);
    message.add_css_class("unixnotis-popup-message");
    message.set_hexpand(true);
    let title_lines = i32::from(config.title_lines);
    let body_lines = config.body_lines.map_or(default_lines, i32::from);
    let mut has_image = false;
    if let Some(title) = build_title_label(view, title_lines) {
        message.append(&title);
    }
    if config.image_placement == PopupImagePlacement::AboveBody {
        has_image = append_thumbnail(notification, view, &message);
    }
    if let Some(body) = build_body_label(view, body_lines) {
        message.append(&body);
    }
    if config.image_placement == PopupImagePlacement::BelowBody {
        has_image = append_thumbnail(notification, view, &message);
    }
    if view.kind == NotificationKind::Communication {
        if let Some(note) = build_reply_note(view) {
            message.append(&note);
        }
    }
    (message, has_image)
}

fn append_thumbnail(
    notification: &NotificationView,
    view: &NotificationPresentation,
    content: &gtk::Box,
) -> bool {
    if view.media.thumbnail != ThumbnailKind::Content {
        return false;
    }
    let Some(image) = UiState::build_content_image_widget(notification) else {
        return false;
    };

    // Content pixels remain in the dedicated message-media lane
    image.set_halign(gtk::Align::Start);
    image.add_css_class("unixnotis-popup-content-image");
    content.append(&image);
    true
}

fn popup_accessible_label(view: &NotificationPresentation) -> String {
    let mut parts = vec![view.identity.primary_label.trim()];
    if let Some(trust) = view.trust.short_label.as_deref() {
        parts.push(trust.trim());
    }
    if let Some(claim) = view.identity.secondary_claim.as_deref() {
        parts.push(claim.trim());
    }
    if !view.title.trim().is_empty() {
        parts.push(view.title.trim());
    }
    if let Some(body) = view.body.as_deref().filter(|body| !body.trim().is_empty()) {
        parts.push(body.trim());
    }
    parts.join(". ")
}

#[cfg(test)]
#[path = "tests/layout.rs"]
mod tests;
