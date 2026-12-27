//! Card state classes and widget visibility

use gtk::prelude::*;
use unixnotis_core::{hooks, NotificationView, Urgency};
use unixnotis_ui::presentation::{NotificationPresentation, TrustLevel};

use super::super::stack::{set_stack_layer_margins, stack_layer_visibility};
use super::super::state::NotificationRowWidgets;
use super::labels::has_visible_text;
use crate::ui::notifications::item::RowData;

pub(super) fn apply_visual_state(
    row: &NotificationRowWidgets,
    data: &RowData,
    notification: &NotificationView,
    presentation: &NotificationPresentation,
    has_actions: bool,
    has_thumbnail: bool,
) {
    let card = &row.card;
    apply_rule_class(row, notification.card.style_class());
    super::layout::apply_notification_layout(row, data.presentation.layout);
    row.decoration.set_config(data.presentation.decoration);
    let is_critical = notification.urgency == Urgency::Critical as u8;
    let group_owns_identity = data.group_owns_identity();
    // Removing the hidden identity row also removes its old inter-row breathing room
    card.set_spacing(if group_owns_identity { 2 } else { 6 });
    // Theme changes update recycled rows without rebuilding the GTK child tree
    row.card_plate.set_corners(card_corners_for_row(data));
    // Explicit state updates prevent recycled rows from retaining stale classes
    set_class_state(card, hooks::shared_state::CRITICAL, is_critical);
    for (level, class_name) in [
        (TrustLevel::Verified, "verified"),
        (TrustLevel::Unresolved, "unresolved"),
        (TrustLevel::Conflict, "conflict"),
        (TrustLevel::Relay, "relay"),
    ] {
        set_class_state(card, class_name, presentation.trust.level == level);
    }
    set_class_state(
        card,
        "recognized",
        matches!(
            presentation.trust.level,
            TrustLevel::SystemAssociated
                | TrustLevel::PortalAssociated
                | TrustLevel::UserAssociated
        ),
    );
    set_widget_visible_if_changed(&row.urgency_badge, is_critical);
    set_class_state(card, hooks::shared_state::ACTIVE, data.is_active);
    set_class_state(
        card,
        hooks::shared_state::COLLAPSED_GROUP_PREVIEW,
        data.collapsed_group_preview,
    );
    set_class_state(
        &row.card_plate,
        hooks::shared_state::COLLAPSED_GROUP_PREVIEW,
        data.collapsed_group_preview,
    );
    let layers = stack_layer_visibility(data.stack_depth);
    set_stack_layer_margins(
        &row.card_plate,
        data.stack_depth > 0,
        data.collapsed_group_preview || data.expanded,
    );
    set_widget_visible_if_changed(&row.stack_middle, layers.middle);
    set_widget_visible_if_changed(&row.stack_back, layers.back);
    let grouped = data.collapsed_group_preview || data.expanded;
    set_class_state(card, hooks::panel_card::GROUPED, grouped);
    set_class_state(&row.card_plate, hooks::panel_card::GROUPED, grouped);
    // Group headers own identity details while child rows stay message-first
    set_class_state(card, "group-owned-identity", group_owns_identity);
    set_class_state(&row.card_plate, "group-owned-identity", group_owns_identity);
    set_class_state(
        card,
        hooks::panel_card::HAS_SUMMARY,
        has_visible_text(&notification.summary),
    );
    set_class_state(
        card,
        hooks::panel_card::HAS_BODY,
        has_visible_text(&notification.body),
    );
    set_class_state(card, hooks::panel_card::HAS_ACTIONS, has_actions);
    set_class_state(card, hooks::panel_card::NO_ACTIONS, !has_actions);
    set_class_state(card, hooks::panel_card::HAS_THUMBNAIL, has_thumbnail);
    set_class_state(card, hooks::panel_card::NO_THUMBNAIL, !has_thumbnail);
}

const fn card_corners_for_row(data: &RowData) -> unixnotis_core::CutCorners {
    // Every separated foreground card keeps the configured complete silhouette
    data.presentation.card_corners
}

fn set_class_state<W: IsA<gtk::Widget>>(root: &W, class_name: &str, enabled: bool) {
    // Guard CSS churn so GTK does not reprocess matching classes
    if enabled {
        if !root.has_css_class(class_name) {
            root.add_css_class(class_name);
        }
    } else if root.has_css_class(class_name) {
        root.remove_css_class(class_name);
    }
}

pub(super) fn set_widget_visible_if_changed<W: IsA<gtk::Widget>>(widget: &W, visible: bool) {
    // Stable visibility avoids unnecessary GTK property notifications
    if widget.get_visible() != visible {
        widget.set_visible(visible);
    }
}

pub(super) fn apply_rule_class(row: &NotificationRowWidgets, next: Option<String>) {
    let mut current = row.rule_class.borrow_mut();
    if *current == next {
        return;
    }
    if let Some(old) = current.as_deref() {
        row.card.remove_css_class(old);
    }
    if let Some(class) = next.as_deref() {
        row.card.add_css_class(class);
    }
    *current = next;
}
