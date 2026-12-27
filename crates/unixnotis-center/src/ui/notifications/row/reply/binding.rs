//! Notification binding and action-button behavior for inline replies

use gtk::prelude::*;
use unixnotis_core::NotificationView;

use super::lifecycle::invalidate_reply_attempt;
use super::presentation::{clear_reply_error, update_submit_content, DEFAULT_PLACEHOLDER};
use super::state::InlineReplyWidgets;

pub(in super::super) fn configure_inline_reply(
    widgets: &InlineReplyWidgets,
    notification: &NotificationView,
) {
    // The row binds only an authorized live reply after checking the shared presentation
    widgets.reset_for_recycle();
    widgets.state.bound.set(Some(notification.key()));
    let reply = &notification.inline_reply;
    // KDE hints customize only presentation and never change reply eligibility
    let placeholder = if reply.placeholder.is_empty() {
        DEFAULT_PLACEHOLDER
    } else {
        &reply.placeholder
    };
    widgets.entry.set_placeholder_text(Some(placeholder));
    update_submit_content(
        &widgets.send_button,
        &reply.submit_label,
        &reply.submit_icon,
    );
}

fn reset_reply_form(widgets: &InlineReplyWidgets) {
    // Every invalidation clears local-only state before the row can be reused
    widgets.entry.set_sensitive(true);
    widgets.entry.set_text("");
    widgets.send_button.set_sensitive(false);
    clear_reply_error(&widgets.error_label);
    widgets.revealer.set_reveal_child(false);
}

impl InlineReplyWidgets {
    pub(in super::super) fn reset_for_recycle(&self) {
        // A new or already unbound form has no previous draft to reset
        if self.state.bound.take().is_none() {
            return;
        }
        invalidate_reply_attempt(&self.state);
        reset_reply_form(self);
    }
}

pub(in super::super) fn connect_inline_reply_button(
    button: &gtk::Button,
    widgets: &InlineReplyWidgets,
) {
    let revealer = widgets.revealer.clone();
    let entry = widgets.entry.clone();
    let state = widgets.state.clone();
    let target = state.bound.get();
    button.connect_clicked(move |_| {
        // Delayed clicks must never reveal a recycled editor for a different generation
        if target.is_none() || state.bound.get() != target || state.submitted.get() {
            return;
        }
        revealer.set_reveal_child(true);
        entry.grab_focus();
    });
}
