//! Visual state updates for notification rows

use std::rc::Rc;

use gtk::prelude::*;
use unixnotis_core::{hooks, Action, CutCorners, NotificationMetadataConfig, Urgency};
use unixnotis_ui::presentation::NotificationPresentation;

use crate::ui::icons::IconResolver;

use super::super::super::state::IconSignature;
use super::super::super::test_support::{
    child_count, notification_row, notification_row_with_receiver, row_data, sample_notification,
    RowFlags,
};
use super::{clear_notification_row, update_notification_row};

fn icon_signature(notification: &unixnotis_core::NotificationView) -> IconSignature {
    // Test-only construction stays beside the tests while production consumes a shared presentation
    IconSignature::from_presentation(
        notification,
        &NotificationPresentation::from_view(notification),
    )
}

#[test]
fn icon_signature_changes_when_trust_presentation_changes() {
    let verified = sample_notification();
    let mut suspicious = verified.clone();
    // Keep resolver inputs unchanged to isolate the trust-state regression
    suspicious.attribution.status = unixnotis_core::AttributionStatus::Conflict;
    suspicious.attribution.assurance = unixnotis_core::IdentityAssurance::Conflict;
    suspicious.attribution.interactions = unixnotis_core::InteractionPolicies::DENY;

    assert_ne!(
        icon_signature(&verified),
        icon_signature(&suspicious),
        "trust changes must refresh a recycled row badge"
    );
}

#[test]
fn claimed_application_branding_changes_the_icon_signature() {
    let mut first = sample_notification();
    first.attribution = unixnotis_core::NotificationAttribution::unresolved(
        "Example Application",
        unixnotis_core::AttributionReason::MissingSenderEvidence,
        "generic unresolved fixture",
        "unknown:example".to_string(),
    );
    first.image.claimed_desktop_id = "org.example.First.desktop".to_string();

    let mut second = first.clone();
    second.image.claimed_desktop_id = "org.example.Second.desktop".to_string();

    assert_ne!(icon_signature(&first), icon_signature(&second));
}

#[gtk::test]
fn claimed_application_branding_refreshes_a_recycled_row_icon_signature() {
    let (_root, row) = notification_row();
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(2);
    let resolver = IconResolver::new();

    let mut first = sample_notification();
    first.attribution = unixnotis_core::NotificationAttribution::unresolved(
        "Example Application",
        unixnotis_core::AttributionReason::MissingSenderEvidence,
        "generic unresolved fixture",
        "unknown:example".to_string(),
    );
    first.image.claimed_desktop_id = "org.example.First.desktop".to_string();
    let mut first_data = row_data(Rc::new(first), RowFlags::default());
    first_data.presentation.layout.grouping = unixnotis_core::NotificationGrouping::Flat;

    update_notification_row(&row, &first_data, &resolver, &command_tx);
    let first_signature = row.icon_sig.borrow().clone();
    assert!(first_signature.is_some());

    let mut second = sample_notification();
    second.attribution = unixnotis_core::NotificationAttribution::unresolved(
        "Example Application",
        unixnotis_core::AttributionReason::MissingSenderEvidence,
        "generic unresolved fixture",
        "unknown:example".to_string(),
    );
    second.image.claimed_desktop_id = "org.example.Second.desktop".to_string();
    let mut second_data = row_data(Rc::new(second), RowFlags::default());
    second_data.presentation.layout.grouping = unixnotis_core::NotificationGrouping::Flat;

    update_notification_row(&row, &second_data, &resolver, &command_tx);

    assert_ne!(*row.icon_sig.borrow(), first_signature);
}

#[gtk::test]
fn close_control_ignores_unbound_rows_and_keeps_the_bound_generation() {
    let (_root, row, mut command_rx) = notification_row_with_receiver();

    row.close_button.emit_clicked();
    assert!(
        command_rx.try_recv().is_err(),
        "an unbound recycled control must not dismiss notification zero"
    );

    row.notify_key.set(unixnotis_core::NotificationKey {
        id: 7,
        generation: 11,
    });
    row.close_button.emit_clicked();
    assert!(matches!(
        command_rx.try_recv(),
        Ok(crate::control::UiCommand::Dismiss(notification))
            if notification.id == 7 && notification.generation == 11
    ));
}

#[gtk::test]
fn clearing_a_recycled_row_removes_old_content_and_controls() {
    let (_root, row) = notification_row();
    let data = row_data(Rc::new(sample_notification()), RowFlags::default());
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(2);

    update_notification_row(&row, &data, &IconResolver::new(), &command_tx);
    assert_eq!(row.summary_label.text().as_str(), "summary");
    assert!(row.card.get_visible());

    clear_notification_row(&row, &IconResolver::new());

    assert!(row.summary_label.text().is_empty());
    assert!(row.body_label.text().is_empty());
    assert!(row.app_label.text().is_empty());
    assert!(!row.card.get_visible());
    assert!(!row.header.get_visible());
    assert!(row.actions_box.first_child().is_none());
    assert_eq!(row.notify_key.get().id, 0);
}

#[gtk::test]
fn rebinding_after_clear_restores_wrapper_and_actions() {
    let (_root, row) = notification_row();
    let first = row_data(
        Rc::new(sample_notification()),
        RowFlags {
            is_active: true,
            ..Default::default()
        },
    );
    let mut second_notification = sample_notification();
    second_notification.id = 2;
    second_notification.generation = 2;
    second_notification.summary = "second summary".to_string();
    second_notification.actions = vec![unixnotis_core::Action {
        key: "open".to_string(),
        label: "Open".to_string(),
    }];
    let second = row_data(
        Rc::new(second_notification),
        RowFlags {
            is_active: true,
            ..Default::default()
        },
    );
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(4);

    update_notification_row(&row, &first, &IconResolver::new(), &command_tx);
    clear_notification_row(&row, &IconResolver::new());
    update_notification_row(&row, &second, &IconResolver::new(), &command_tx);

    assert!(row.card_plate.get_visible());
    assert!(row.card.get_visible());
    assert_eq!(row.summary_label.text().as_str(), "second summary");
    assert!(row.actions_box.get_visible());
    assert!(child_count(&row.actions_box) > 0);
}

#[gtk::test]
fn update_notification_row_applies_state_classes_and_text() {
    let (_root, row) = notification_row();
    let mut notification = sample_notification();
    notification.urgency = Urgency::Critical as u8;
    let notification = Rc::new(notification);
    let expected_key = notification.key();
    let data = row_data(
        notification,
        RowFlags {
            is_active: true,
            collapsed_group_preview: true,
            ..Default::default()
        },
    );
    let (command_tx, _rx) = tokio::sync::mpsc::channel(4);

    update_notification_row(&row, &data, &IconResolver::new(), &command_tx);

    assert!(row.card.has_css_class(hooks::shared_state::CRITICAL));
    assert!(row.card.has_css_class(hooks::shared_state::ACTIVE));
    assert!(row
        .card
        .has_css_class(hooks::shared_state::COLLAPSED_GROUP_PREVIEW));
    assert!(row.card.has_css_class(hooks::panel_card::GROUPED));
    assert!(row.card.has_css_class("group-owned-identity"));
    assert!(!row.app_label.get_visible());
    assert!(!row.icon.get_visible());
    assert!(row.header.get_visible());
    assert_eq!(row.card.spacing(), 2);
    assert!(row.urgency_badge.get_visible());
    assert_eq!(row.urgency_badge.text().as_str(), "Critical");
    assert!(!row.card.has_css_class(hooks::panel_card::HAS_THUMBNAIL));
    assert!(row.card.has_css_class(hooks::panel_card::NO_THUMBNAIL));
    assert_eq!(row.app_label.text().as_str(), "demo");
    assert_eq!(row.summary_label.text().as_str(), "summary");
    assert_eq!(row.body_label.text().as_str(), "body");
    assert_eq!(row.notify_key.get(), expected_key);
    assert!(row.icon_sig.borrow().is_none());
}

#[gtk::test]
fn notification_actions_live_inside_the_message_column() {
    let (_root, row) = notification_row();
    let mut notification = sample_notification();
    notification.actions.push(Action {
        key: "open".to_string(),
        label: "View".to_string(),
    });
    let data = row_data(
        Rc::new(notification),
        RowFlags {
            is_active: true,
            ..Default::default()
        },
    );
    let (command_tx, _rx) = tokio::sync::mpsc::channel(4);

    update_notification_row(&row, &data, &IconResolver::new(), &command_tx);

    let parent = row
        .actions_box
        .parent()
        .expect("actions should have a parent");
    assert!(parent == row.text_stack.clone().upcast::<gtk::Widget>());
    assert!(row.actions_box.get_visible());
}

#[gtk::test]
fn recycled_panel_row_hides_critical_badge_after_urgency_returns_to_normal() {
    let (_root, row) = notification_row();
    let mut critical = sample_notification();
    critical.urgency = Urgency::Critical as u8;
    let critical = row_data(Rc::new(critical), RowFlags::default());
    let normal = row_data(Rc::new(sample_notification()), RowFlags::default());
    let (command_tx, _rx) = tokio::sync::mpsc::channel(4);

    update_notification_row(&row, &critical, &IconResolver::new(), &command_tx);
    assert!(row.urgency_badge.get_visible());

    update_notification_row(&row, &normal, &IconResolver::new(), &command_tx);
    assert!(!row.card.has_css_class(hooks::shared_state::CRITICAL));
    assert!(!row.urgency_badge.get_visible());
}

#[gtk::test]
fn singleton_notification_row_keeps_identity_in_the_shared_header() {
    let (_root, row) = notification_row();
    let data = row_data(Rc::new(sample_notification()), RowFlags::default());
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(2);

    update_notification_row(&row, &data, &IconResolver::new(), &command_tx);

    assert!(!row.app_label.get_visible());
    assert!(row.header.get_visible());
    assert!(row.close_button.get_visible());
    assert_eq!(row.card.spacing(), 2);
    assert_eq!(row.app_label.text().as_str(), "demo");
    assert!(row.icon_sig.borrow().is_none());
}

#[gtk::test]
fn relay_singleton_card_hides_identity_owned_by_its_shared_header() {
    let (_root, row) = notification_row();
    let mut notification = sample_notification();
    notification.attribution = unixnotis_core::NotificationAttribution::relay(
        "Example Chat",
        "Sent via /usr/bin/notify-send",
        "relay:notify-send:example-chat".to_string(),
    );
    let data = row_data(Rc::new(notification), RowFlags::default());
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(2);

    update_notification_row(&row, &data, &IconResolver::new(), &command_tx);

    assert_eq!(row.app_label.text().as_str(), "Command-line notification");
    assert_eq!(
        row.secondary_claim.text().as_str(),
        "App label: Example Chat"
    );
    assert!(!row.secondary_claim.get_visible());
    assert!(!row.trust_chip.get_visible());
    assert!(row.card.has_css_class("relay"));
    assert!(!row.card.has_css_class("conflict"));
}

#[gtk::test]
fn panel_text_limits_keep_compact_rows_content_driven() {
    let (root, row) = notification_row();
    let close = descendant_with_class(root.upcast_ref(), "unixnotis-panel-close")
        .expect("panel close button");

    assert_eq!(row.summary_label.lines(), 2);
    assert_eq!(row.body_label.lines(), 5);
    assert_eq!(close.parent().as_ref(), Some(row.header.upcast_ref()));
}

#[gtk::test]
fn grouped_relay_row_hides_identity_details_owned_by_the_group_header() {
    let (_root, row) = notification_row();
    let mut notification = sample_notification();
    notification.attribution = unixnotis_core::NotificationAttribution::relay(
        "Example Chat",
        "Sent via /usr/bin/notify-send",
        "relay:notify-send:example-chat".to_string(),
    );
    let data = row_data(
        Rc::new(notification),
        RowFlags {
            collapsed_group_preview: true,
            ..Default::default()
        },
    );
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(2);

    update_notification_row(&row, &data, &IconResolver::new(), &command_tx);

    assert!(!row.app_label.get_visible());
    assert!(!row.secondary_claim.get_visible());
    assert!(!row.trust_chip.get_visible());
    assert!(!row.icon.get_visible());
    assert!(row.header.get_visible());
    assert!(row.close_button.get_visible());
}

#[gtk::test]
fn expanded_group_rows_keep_identity_in_the_shared_header() {
    let (_root, row) = notification_row();
    let data = row_data(
        Rc::new(sample_notification()),
        RowFlags {
            collapsed_group_preview: false,
            ..Default::default()
        },
    );
    let mut data = data;
    data.expanded = true;
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(2);

    update_notification_row(&row, &data, &IconResolver::new(), &command_tx);

    assert!(!row.app_label.get_visible());
    assert!(row.card.has_css_class("group-owned-identity"));
    assert_eq!(row.card.spacing(), 2);
}

#[gtk::test]
fn collapsed_group_preview_uses_readable_surface_above_stack_layers() {
    let (root, row) = notification_row();
    let mut data = row_data(
        Rc::new(sample_notification()),
        RowFlags {
            collapsed_group_preview: true,
            ..Default::default()
        },
    );
    // Two hidden notifications are required for both rear stack layers
    data.stack_depth = 2;
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(2);

    update_notification_row(&row, &data, &IconResolver::new(), &command_tx);

    let stack = root
        .first_child()
        .and_then(|wrapper| wrapper.first_child())
        .and_then(|top| top.next_sibling())
        .and_downcast::<gtk::Grid>()
        .expect("notification decoration should contain one measured stack grid");
    let stack_child_count =
        std::iter::successors(stack.first_child(), gtk::prelude::WidgetExt::next_sibling).count();
    assert_eq!(stack_child_count, 3);
    assert!(row.stack_middle.get_visible());
    assert!(row.stack_back.get_visible());
    assert!(row.card_plate.get_visible());
    assert!(
        row.card
            .has_css_class(hooks::shared_state::COLLAPSED_GROUP_PREVIEW),
        "the single readable surface should retain collapsed preview state"
    );
}

#[gtk::test]
fn recycled_standalone_row_clears_identity_cache_when_it_becomes_grouped() {
    let (_root, row) = notification_row();
    let notification = Rc::new(sample_notification());
    let standalone = row_data(notification.clone(), RowFlags::default());
    let grouped = row_data(
        notification,
        RowFlags {
            collapsed_group_preview: true,
            ..Default::default()
        },
    );
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(2);

    update_notification_row(&row, &standalone, &IconResolver::new(), &command_tx);
    assert!(
        row.icon_sig.borrow().is_none(),
        "application identity belongs to the shared header"
    );

    update_notification_row(&row, &grouped, &IconResolver::new(), &command_tx);
    assert!(
        row.icon_sig.borrow().is_none(),
        "grouped rows must release identity state owned by their group header"
    );
}

#[gtk::test]
fn compact_rows_hide_optional_time_until_metadata_is_enabled() {
    let (_root, row) = notification_row();
    let notification = Rc::new(sample_notification());
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(2);
    let current = row_data(notification.clone(), RowFlags::default());

    update_notification_row(&row, &current, &IconResolver::new(), &command_tx);

    assert!(!row.meta_top.get_visible());
    assert!(!row.time_badge.get_visible());
    assert!(
        row.time_badge.text().is_empty(),
        "hidden time needs no formatting"
    );
    assert!(!row.meta_label.get_visible());
    assert!(!row.footer.get_visible());
    assert!(!row.footer_left.get_visible());
    assert!(!row.footer_right.get_visible());

    let mut missing_time = row_data(notification, RowFlags::default());
    missing_time.presentation.received_at_ms = 0;
    update_notification_row(&row, &missing_time, &IconResolver::new(), &command_tx);

    assert!(!row.meta_top.get_visible());
    assert!(!row.time_badge.get_visible());
}

fn descendant_with_class(widget: &gtk::Widget, class_name: &str) -> Option<gtk::Widget> {
    if widget.has_css_class(class_name) {
        return Some(widget.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(found) = descendant_with_class(&current, class_name) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}

#[gtk::test]
fn popup_suppression_reason_is_rendered_from_the_committed_decision() {
    let (_root, row) = notification_row();
    let mut notification = sample_notification();
    notification.popup_decision = unixnotis_core::PopupDecisionRecord {
        admission_at_commit: unixnotis_core::PopupAdmissionView::Dnd,
        decided_at_unix_ms: 1_000,
        delivery_stage: unixnotis_core::PopupDeliveryStage::Suppressed,
        ..unixnotis_core::PopupDecisionRecord::default()
    };
    let data = row_data(Rc::new(notification), RowFlags::default());
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(2);

    update_notification_row(&row, &data, &IconResolver::new(), &command_tx);

    assert_eq!(
        row.popup_status.text().as_str(),
        "Popup not shown — Do Not Disturb was enabled"
    );
    assert!(row.popup_status.get_visible());
}

#[gtk::test]
fn update_notification_row_shows_metadata_lanes_and_footer_state() {
    let (_root, row) = notification_row();
    let mut notification = sample_notification();
    notification.is_transient = true;
    notification.actions = vec![Action {
        key: "open".to_string(),
        label: "Open".to_string(),
    }];
    let data = row_data(
        Rc::new(notification),
        RowFlags {
            is_active: true,
            show_metadata: true,
            show_thumbnail: true,
            ..Default::default()
        },
    );
    let (command_tx, _rx) = tokio::sync::mpsc::channel(4);

    update_notification_row(&row, &data, &IconResolver::new(), &command_tx);

    assert!(row.meta_top.get_visible());
    assert!(row.footer.get_visible());
    assert!(row.meta_label.get_visible());
    assert_eq!(row.meta_label.text().as_str(), "NOTICE");
    assert!(row.time_badge.get_visible());
    assert_eq!(row.footer_left.text().as_str(), "TRANSIENT");
    assert!(row.footer_right.get_visible());
    assert_eq!(row.footer_right.text().as_str(), "1 ACTION");
}

#[gtk::test]
fn update_notification_row_applies_custom_metadata_and_corner_geometry() {
    let (_root, row) = notification_row();
    let mut notification = sample_notification();
    notification.actions = vec![
        Action {
            key: "open".to_string(),
            label: "Open".to_string(),
        },
        Action {
            key: "save".to_string(),
            label: "Save".to_string(),
        },
    ];
    let corners = CutCorners {
        top_left: 18,
        bottom_right: 12,
        ..CutCorners::default()
    };
    let metadata = NotificationMetadataConfig {
        normal_label: "INFO".to_string(),
        history_label: "ARCHIVE".to_string(),
        action_count_many: "{count} OPTIONS".to_string(),
        ..NotificationMetadataConfig::default()
    };
    let data = row_data(
        Rc::new(notification),
        RowFlags {
            show_metadata: true,
            metadata: Some(metadata),
            card_corners: corners,
            ..Default::default()
        },
    );
    let (command_tx, _rx) = tokio::sync::mpsc::channel(4);

    update_notification_row(&row, &data, &IconResolver::new(), &command_tx);

    assert_eq!(row.meta_label.text().as_str(), "INFO");
    assert_eq!(row.footer_left.text().as_str(), "ARCHIVE");
    assert!(!row.footer_right.get_visible());
    assert!(row.footer_right.text().is_empty());
    assert_eq!(row.card_plate.corners(), corners);
}

#[gtk::test]
fn separated_group_rows_keep_complete_configured_cut_corners() {
    let (_root, row) = notification_row();
    let corners = CutCorners {
        top_left: 8,
        top_right: 9,
        bottom_right: 10,
        bottom_left: 11,
    };
    let mut middle = row_data(
        Rc::new(sample_notification()),
        RowFlags {
            card_corners: corners,
            ..Default::default()
        },
    );
    middle.expanded = true;
    let (command_tx, _rx) = tokio::sync::mpsc::channel(1);

    update_notification_row(&row, &middle, &IconResolver::new(), &command_tx);
    assert_eq!(row.card_plate.corners(), corners);
}

#[gtk::test]
fn update_notification_row_marks_an_empty_action_set_as_unavailable() {
    let (_root, row) = notification_row();
    let data = row_data(Rc::new(sample_notification()), RowFlags::default());
    let (command_tx, _rx) = tokio::sync::mpsc::channel(1);

    update_notification_row(&row, &data, &IconResolver::new(), &command_tx);

    assert!(!row.card.has_css_class(hooks::panel_card::HAS_ACTIONS));
    assert!(row.card.has_css_class(hooks::panel_card::NO_ACTIONS));
}

#[gtk::test]
fn update_notification_row_hides_metadata_labels_with_empty_custom_copy() {
    let (_root, row) = notification_row();
    let metadata = NotificationMetadataConfig {
        critical_label: String::new(),
        low_label: String::new(),
        normal_label: String::new(),
        relative_now: String::new(),
        relative_minutes: String::new(),
        relative_hours: String::new(),
        relative_days: String::new(),
        transient_label: String::new(),
        live_label: String::new(),
        history_label: String::new(),
        action_count_one: String::new(),
        action_count_many: String::new(),
    };
    let data = row_data(
        Rc::new(sample_notification()),
        RowFlags {
            show_metadata: true,
            metadata: Some(metadata),
            ..Default::default()
        },
    );
    let (command_tx, _rx) = tokio::sync::mpsc::channel(1);

    update_notification_row(&row, &data, &IconResolver::new(), &command_tx);

    assert!(!row.meta_label.get_visible());
    assert!(!row.time_badge.get_visible());
    assert!(!row.footer_left.get_visible());
    assert!(!row.footer_right.get_visible());
}

#[gtk::test]
fn recycled_notification_rows_release_decoration_space() {
    let (root, row) = notification_row();
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(2);
    let resolver = IconResolver::new();
    let mut data = row_data(Rc::new(sample_notification()), RowFlags::default());
    data.presentation.decoration.top_height = 28;
    data.presentation.decoration.bottom_height = 10;
    update_notification_row(&row, &data, &resolver, &command_tx);
    let decorated_height = root.measure(gtk::Orientation::Vertical, 400).1;

    clear_notification_row(&row, &resolver);
    let cleared_height = root.measure(gtk::Orientation::Vertical, 400).1;
    assert!(
        cleared_height < decorated_height,
        "unbound rows must release decoration and card height"
    );

    data.presentation.decoration = unixnotis_core::NotificationDecorationConfig::default();
    update_notification_row(&row, &data, &resolver, &command_tx);
    let plain_height = root.measure(gtk::Orientation::Vertical, 400).1;
    assert_eq!(
        decorated_height - plain_height,
        38,
        "decoration slots must reserve exactly their configured height"
    );
    assert!(
        row.close_button.get_visible(),
        "decorations must preserve the dismiss control"
    );
}
