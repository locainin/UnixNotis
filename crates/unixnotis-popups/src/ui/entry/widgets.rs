//! Shared small primitives used by every popup kind

use gtk::pango::{EllipsizeMode, WrapMode};
use gtk::prelude::*;
use gtk::Align;
use unixnotis_core::{hooks, NotificationView};
use unixnotis_ui::presentation::{
    build_semantic_badge, NotificationPresentation, ReplyPresentation, SenderVisualPresentation,
    TrustPresentation,
};

use crate::ui::UiState;
use unixnotis_ui::presentation::default_activation::mark_interactive;

pub(super) fn build_application_identity(
    state: &mut UiState,
    notification: &NotificationView,
    view: &NotificationPresentation,
    size: i32,
) -> gtk::Box {
    // Application branding and trust are separate presentation decisions
    let icon_size = size.clamp(18, 22);
    let icon = if view.trust.level.semantic_badge_is_authoritative() {
        // A warning state never falls back to caller-provided branding
        build_semantic_badge(view.identity.badge, icon_size)
    } else {
        state
            .build_app_icon_widget(notification, icon_size)
            .or_else(|| build_semantic_badge(view.identity.badge, icon_size))
    }
    .unwrap_or_else(|| gtk::Image::from_icon_name("application-x-executable-symbolic"));
    build_identity_slot(icon, view, size, icon_size, true)
}

pub(super) fn build_conversation_avatar(
    notification: &NotificationView,
    view: &NotificationPresentation,
    size: i32,
) -> Option<gtk::Box> {
    // Bounded in-memory pixels are a conversation visual, even when trust is unresolved
    if size == 0 || view.visuals.sender != SenderVisualPresentation::ConversationAvatar {
        return None;
    }

    let icon = UiState::build_conversation_avatar_widget(notification, size)?;
    Some(build_identity_slot(icon, view, size, size, false))
}

fn build_identity_slot(
    icon: gtk::Image,
    view: &NotificationPresentation,
    size: i32,
    icon_size: i32,
    is_application: bool,
) -> gtk::Box {
    icon.set_pixel_size(icon_size);
    icon.set_size_request(icon_size, icon_size);
    icon.set_valign(Align::Center);
    icon.set_halign(Align::Center);

    // The child can expand inside its fixed visual allocation for centering
    icon.set_hexpand(true);
    icon.set_vexpand(true);
    icon.set_accessible_role(gtk::AccessibleRole::Presentation);
    if is_application {
        icon.add_css_class("unixnotis-popup-icon");
    }
    let slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    slot.set_size_request(size, size);
    slot.set_halign(Align::Start);
    slot.set_valign(Align::Start);

    // Stop child expansion from making the adjacent message column drift
    slot.set_hexpand(false);
    slot.set_vexpand(false);

    if is_application {
        // A compact header icon must not become a second message card
        slot.add_css_class("unixnotis-popup-application-icon-slot");
        slot.add_css_class(view.trust.level.css_class());
    } else {
        slot.add_css_class("unixnotis-popup-conversation-avatar-slot");
    }
    slot.append(&icon);
    slot
}

pub(super) struct IdentityHeader {
    pub(super) identity: gtk::Box,
    pub(super) trailing: gtk::Box,
    pub(super) time: Option<gtk::Label>,
}

pub(super) fn build_identity_header(
    view: &NotificationPresentation,
    timestamp_visible: bool,
) -> IdentityHeader {
    let identity = gtk::Box::new(gtk::Orientation::Vertical, 1);
    identity.add_css_class("unixnotis-popup-identity-row");
    identity.set_hexpand(true);
    identity.set_halign(Align::Fill);

    // The application name and trust chip share one compact header line
    let identity_top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    identity_top.set_hexpand(true);

    let app = gtk::Label::new(Some(&view.identity.primary_label));
    app.set_xalign(0.0);
    app.set_hexpand(true);
    app.set_halign(Align::Fill);
    app.set_single_line_mode(true);
    app.set_ellipsize(EllipsizeMode::End);
    app.add_css_class("unixnotis-popup-app-name");
    if let Some(details) = view.trust.details_label.as_deref() {
        // Raw paths remain available on demand without entering normal card content
        app.set_tooltip_text(Some(details));
    }
    identity_top.append(&app);

    if let Some(chip) = build_trust_chip(&view.trust) {
        identity_top.append(&chip);
    }
    identity.append(&identity_top);

    // Attribution context belongs under the application header, not the message body
    if let Some(claim) = build_secondary_claim(view) {
        identity.append(&claim);
    }

    let trailing = gtk::Box::new(gtk::Orientation::Vertical, 2);
    trailing.add_css_class("unixnotis-popup-trailing");
    trailing.set_halign(Align::End);
    trailing.set_valign(Align::Start);
    // Keep close-button clearance even when the timestamp is hidden
    trailing.set_margin_end(30);
    let time = timestamp_visible.then(|| {
        trailing.set_size_request(42, -1);
        let time = gtk::Label::new(Some(&view.timestamp));
        time.set_single_line_mode(true);
        time.set_halign(Align::End);
        time.add_css_class("unixnotis-popup-time");
        trailing.append(&time);
        time
    });

    let urgency = build_urgency_badge(view.critical);
    urgency.set_halign(Align::End);
    trailing.append(&urgency);
    IdentityHeader {
        identity,
        trailing,
        time,
    }
}

pub(super) fn build_title_label(
    view: &NotificationPresentation,
    line_limit: i32,
) -> Option<gtk::Label> {
    if view.title.trim().is_empty() {
        return None;
    }

    Some(message_label(
        &view.title,
        line_limit,
        "unixnotis-popup-summary",
    ))
}

pub(super) fn build_body_label(
    view: &NotificationPresentation,
    line_limit: i32,
) -> Option<gtk::Label> {
    Some(message_label(
        view.body.as_deref()?,
        line_limit,
        "unixnotis-popup-body",
    ))
}

fn message_label(text: &str, line_limit: i32, class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_wrap_mode(WrapMode::WordChar);
    label.set_ellipsize(EllipsizeMode::End);
    label.set_lines(line_limit);
    label.add_css_class(class);
    label
}

pub(super) fn build_reply_note(view: &NotificationPresentation) -> Option<gtk::Label> {
    if view.trust.reply != ReplyPresentation::Unavailable {
        return None;
    }

    let note = gtk::Label::new(Some("Reply unavailable"));
    note.set_xalign(0.0);
    note.add_css_class("unixnotis-popup-footer-note");
    Some(note)
}

pub(super) fn build_secondary_claim(view: &NotificationPresentation) -> Option<gtk::Label> {
    let text = view.identity.secondary_claim.as_deref()?;
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    // Provenance context stays one quiet metadata line instead of changing card height
    label.set_single_line_mode(true);
    label.set_ellipsize(EllipsizeMode::End);
    label.add_css_class("unixnotis-popup-secondary-claim");
    Some(label)
}

pub(super) fn build_close_button() -> gtk::Button {
    let close = gtk::Button::from_icon_name("window-close-symbolic");
    close.add_css_class("unixnotis-popup-close");
    close.set_halign(Align::End);
    close.set_tooltip_text(Some("Dismiss notification"));
    mark_interactive(&close);
    close
}

fn build_urgency_badge(is_critical: bool) -> gtk::Label {
    let badge = gtk::Label::new(Some("!"));
    // The stable node keeps header spacing predictable across urgency changes
    badge.add_css_class(hooks::urgency::BADGE);
    badge.set_single_line_mode(true);
    badge.set_tooltip_text(Some("Critical notification"));
    badge.update_property(&[gtk::accessible::Property::Label("Critical notification")]);
    badge.set_visible(is_critical);
    badge
}

fn build_trust_chip(trust: &TrustPresentation) -> Option<gtk::Label> {
    let label = trust.short_label.as_deref()?;
    let chip = gtk::Label::new(Some(label));
    chip.set_single_line_mode(true);
    chip.add_css_class("unixnotis-popup-trust-chip");
    chip.add_css_class(trust.level.css_class());
    if let Some(details) = trust.details_label.as_deref() {
        // Detailed evidence remains one hover or keyboard query away
        chip.set_tooltip_text(Some(details));
    }
    Some(chip)
}

#[cfg(test)]
#[path = "tests/widgets.rs"]
mod tests;
