//! Shared three-column popup composition

use gtk::prelude::*;
use std::{cell::Cell, rc::Rc};
use unixnotis_core::{
    NotificationKey, NotificationView, PopupConfig, PopupImagePlacement, PopupPart,
};

use super::widgets::{
    build_application_identity, build_body_label, build_conversation_avatar, build_identity_header,
    build_reply_note, build_title_label,
};
use crate::ui::UiState;
use unixnotis_ui::presentation::{NotificationKind, NotificationPresentation, ThumbnailKind};

const POPUP_APPLICATION_ICON_SIZE: i32 = 24;

pub(in crate::ui) struct RenderedPopup {
    pub(super) widget: gtk::Grid,
    pub(super) has_image: bool,
    pub(super) time: Option<gtk::Label>,
    title: Option<gtk::Label>,
    body: Option<gtk::Label>,
    progress: Option<gtk::ProgressBar>,
    // The close and hover handlers live as long as this specific GTK tree
    pub(super) key: Rc<Cell<NotificationKey>>,
    pub(in crate::ui) hover: Option<Rc<Cell<(NotificationKey, bool)>>>,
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

    // The header row owns application identity and trust context independently
    let header_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header_row.add_css_class("unixnotis-popup-header-row");
    header_row.set_hexpand(true);
    let application_identity =
        build_application_identity(state, notification, view, POPUP_APPLICATION_ICON_SIZE);
    let header = build_identity_header(
        view,
        notification
            .card
            .timestamp_visible
            .unwrap_or(state.config.popups.timestamp_visible),
    );
    header_row.append(&application_identity);
    header_row.append(&header.identity);
    header_row.append(&header.trailing);
    grid.attach(&header_row, 0, 0, 3, 1);

    // Message content is a separate row so the avatar never sizes the app header
    let mut rendered = RenderedPopup {
        widget: grid,
        key: Rc::new(Cell::new(notification.key())),
        hover: None,
        time: header.time,
        title: None,
        body: None,
        progress: None,
        has_image: false,
    };
    let message = rendered.build_message(&state.config.popups, notification, view, default_lines);
    rendered.update_accessibility(view);
    let message_row = gtk::Box::new(
        gtk::Orientation::Horizontal,
        i32::from(state.config.popups.image_spacing),
    );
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
    rendered.widget.attach(&message_row, 0, 1, 3, 1);
    rendered
}

impl RenderedPopup {
    fn build_message(
        &mut self,
        config: &PopupConfig,
        item: &NotificationView,
        view: &NotificationPresentation,
        default_lines: i32,
    ) -> gtk::Box {
        use PopupPart::{Body, Image, Progress, Summary};
        let message = gtk::Box::new(gtk::Orientation::Vertical, i32::from(config.text_spacing));
        message.add_css_class("unixnotis-popup-message");
        message.set_hexpand(true);
        let card = &item.card;
        let placement = card.image_placement.unwrap_or(config.image_placement);
        let title_lines = i32::from(card.title_lines.unwrap_or(config.title_lines));
        let body_lines = card
            .body_lines
            .or(config.body_lines)
            .map_or(default_lines, i32::from);
        let mut append = |part, parent: &gtk::Box| match part {
            Summary => {
                self.title = build_title_label(view, title_lines);
                if let Some(label) = &self.title {
                    parent.append(label);
                }
            }
            Body => {
                self.body = build_body_label(view, body_lines);
                if let Some(label) = &self.body {
                    parent.append(label);
                }
            }
            Image => {
                if placement == PopupImagePlacement::Hidden
                    || view.media.thumbnail != ThumbnailKind::Content
                {
                    return;
                }
                if let Some(image) =
                    UiState::build_content_image_widget(item, config.thumbnail_size)
                {
                    image.set_halign(gtk::Align::Start);
                    image.add_css_class("unixnotis-popup-content-image");
                    parent.append(&image);
                    self.has_image = true;
                }
            }
            Progress => {
                if let Some(percent) = card.progress {
                    let bar = gtk::ProgressBar::new();
                    bar.add_css_class(unixnotis_core::hooks::popup_card::PROGRESS);
                    bar.set_hexpand(true);
                    bar.set_valign(gtk::Align::Center);
                    bar.set_fraction(f64::from(percent) / 100.0);
                    parent.append(&bar);
                    self.progress = Some(bar);
                }
            }
        };
        if let Some(layout) = &config.layout {
            for parts in &layout.rows {
                if let [part] = parts.as_slice() {
                    append(*part, &message);
                } else {
                    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                    row.add_css_class(unixnotis_core::hooks::popup_card::CUSTOM_ROW);
                    for &part in parts {
                        append(part, &row);
                    }
                    if row.first_child().is_some() {
                        message.append(&row);
                    }
                }
            }
        } else {
            let parts = if placement == PopupImagePlacement::AboveBody {
                [Summary, Image, Body, Progress]
            } else {
                [Summary, Body, Image, Progress]
            };
            for part in parts {
                append(part, &message);
            }
        }
        // Keep policy notes outside the optional message parts
        if view.kind == NotificationKind::Communication {
            if let Some(note) = build_reply_note(view) {
                message.append(&note);
            }
        }
        message
    }

    fn update_accessibility(&self, view: &NotificationPresentation) {
        let label = popup_accessible_label(view, self.body.is_some());
        self.widget
            .update_property(&[gtk::accessible::Property::Label(&label)]);
    }

    pub(in crate::ui) fn refresh(&self, item: &NotificationView) {
        let view = NotificationPresentation::from_view(item);
        for (label, text) in [
            (&self.title, view.title.as_str()),
            (&self.body, view.body.as_deref().unwrap_or_default()),
            (&self.time, view.timestamp.as_str()),
        ] {
            if let Some(label) = label {
                if label.text() != text {
                    label.set_text(text);
                }
            }
        }
        if let (Some(bar), Some(percent)) = (&self.progress, item.card.progress) {
            bar.set_fraction(f64::from(percent) / 100.0);
        }
        self.update_accessibility(&view);
        self.key.set(item.key());
    }
}

fn popup_accessible_label(view: &NotificationPresentation, include_body: bool) -> String {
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
    if let Some(body) = view
        .body
        .as_deref()
        .filter(|body| include_body && !body.trim().is_empty())
    {
        parts.push(body.trim());
    }
    parts.join(". ")
}

#[cfg(test)]
#[path = "tests/layout.rs"]
mod tests;
