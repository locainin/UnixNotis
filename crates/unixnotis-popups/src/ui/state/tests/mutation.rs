use crate::ui::support::popup_root;
use gtk::prelude::*;
use unixnotis_core::{
    hooks, CloseReason, Config, ImageData, NotificationImage, NotificationKey, NotificationView,
};

use super::super::{IconCacheEntry, IconResolutionKey, UiState};

use crate::dbus::UiEvent;

#[gtk::test]
fn popup_events_preserve_newest_generation_and_exact_close_identity() {
    let mut state = popup_state("org.unixnotis.PopupMutationEvents");
    let original = notification(7, 1, "original");

    state.handle_event(UiEvent::NotificationAdded(original, true));
    assert_eq!(
        state
            .popups
            .get(&7)
            .expect("original popup should be visible")
            .notification
            .summary,
        "original"
    );

    let duplicate = notification(7, 1, "duplicate");
    // Equal generations cannot replace the payload already accepted by the UI
    state.handle_event(UiEvent::NotificationAdded(duplicate, true));
    assert_eq!(
        state
            .popups
            .get(&7)
            .expect("equal generation should preserve the popup")
            .notification
            .summary,
        "original"
    );

    let replacement = notification(7, 2, "replacement");
    state.handle_event(UiEvent::NotificationUpdated(replacement, true));
    assert_eq!(
        state
            .popups
            .get(&7)
            .expect("newer generation should replace the popup")
            .notification
            .summary,
        "replacement"
    );

    // Late suppressed updates must not remove the newer visible generation
    state.update_popup(notification(7, 1, "late suppression"), false);
    assert_eq!(state.popups[&7].notification.generation, 2);

    // A delayed close for generation one must leave generation two visible
    state.handle_event(UiEvent::NotificationClosed(
        NotificationKey {
            id: 7,
            generation: 1,
        },
        CloseReason::Expired,
    ));
    assert!(state.popups.contains_key(&7));

    // A newer suppressed decision removes the older visible generation
    state.handle_event(UiEvent::NotificationUpdated(
        notification(7, 3, "suppressed"),
        false,
    ));
    assert!(!state.popups.contains_key(&7));

    // The next admitted generation may create the popup again
    state.handle_event(UiEvent::NotificationUpdated(
        notification(7, 4, "restored"),
        true,
    ));
    assert!(state.popups.contains_key(&7));

    state.handle_event(UiEvent::NotificationClosed(
        NotificationKey {
            id: 7,
            generation: 4,
        },
        CloseReason::Expired,
    ));
    assert!(!state.popups.contains_key(&7));
}

#[gtk::test]
fn identical_generation_updates_keep_the_existing_widget() {
    let (mut state, mut command_rx) =
        popup_state_with_commands("org.unixnotis.PopupDuplicateUpdate", 1);
    let original = notification(11, 1, "unchanged");

    state.add_popup(original.clone());
    assert_materialized_and_visible_commands(&mut command_rx, original.key());
    let original_root = popup_root(&state, original.id);

    let original_key = original.key();
    state.update_popup(original, true);

    let current_root = popup_root(&state, 11);
    assert_eq!(current_root, original_root);
    match command_rx
        .try_recv()
        .expect("duplicate update should repair materialization acknowledgement")
    {
        crate::dbus::UiCommand::Materialized(key) => assert_eq!(key, original_key),
        command => panic!("unexpected duplicate-update command: {command:?}"),
    }
    assert!(command_rx.try_recv().is_err());
}

#[gtk::test]
fn same_generation_changes_refresh_visible_content() {
    let (mut state, _commands) = popup_state_with_commands("org.unixnotis.PopupContentRefresh", 1);
    let original = notification(11, 1, "original");
    state.add_popup(original.clone());
    let initial = popup_root(&state, 11);

    let mut changed = original;
    changed.summary = "edited".into();
    state.update_popup(changed.clone(), true);
    let refreshed = popup_root(&state, 11);
    assert_eq!(refreshed, initial);
    assert!(descendant_has_text(refreshed.upcast_ref(), "edited"));

    // A completed icon refresh invalidates the old row even after the dirty flag clears
    state.invalidate_icon_sources();
    state.update_popup(changed, true);
    assert_ne!(popup_root(&state, 11), refreshed);
}

#[gtk::test]
fn queued_duplicate_update_can_materialize_without_rebuilding_payload() {
    let (mut state, mut command_rx) =
        popup_state_with_commands("org.unixnotis.PopupQueuedDuplicate", 0);
    let original = notification(12, 1, "queued");

    state.add_popup(original.clone());
    assert!(state
        .popups
        .get(&original.id)
        .is_some_and(|entry| !entry.is_materialized()));
    assert!(command_rx.try_recv().is_err());

    // A later visibility change makes the existing queued payload eligible
    state.config.popups.max_visible = 1;
    state.update_popup(original.clone(), true);

    assert!(state
        .popups
        .get(&original.id)
        .is_some_and(super::super::super::entry::PopupEntry::is_materialized));
    assert_materialized_and_visible_commands(&mut command_rx, original.key());
}

#[gtk::test]
fn popup_visibility_tracks_the_materialized_visible_slice() {
    let (mut state, mut command_rx) =
        popup_state_with_commands("org.unixnotis.PopupVisibilityState", 1);
    state.update_popup_visibility(false);
    assert!(!state.popup_window.is_visible());

    let notification = notification(13, 1, "visible");
    state.add_popup(notification.clone());
    assert_materialized_and_visible_commands(&mut command_rx, notification.key());
    assert!(state.popup_window.is_visible());

    state.remove_popup_if_generation(notification.key());
    assert!(!state.popup_window.is_visible());
}

#[gtk::test]
fn popup_image_builders_distinguish_content_badges_and_missing_sources() {
    let mut state = popup_state("org.unixnotis.PopupMutationImages");
    let mut content = notification(8, 1, "content");
    content.category = "image.photo".to_string();
    content.image = NotificationImage {
        content_image: ImageData {
            width: 2,
            height: 1,
            rowstride: 8,
            has_alpha: true,
            bits_per_sample: 8,
            channels: 4,
            data: vec![255; 8],
        },
        ..NotificationImage::default()
    };
    // Image categories retain real content even when the thumbnail is compact
    assert!(UiState::build_content_image_widget(&content, 64).is_some());
    let content_root = state.build_popup_widgets(&content).root;
    assert!(content_root.has_css_class(hooks::popup_card::HAS_IMAGE));
    assert!(descendant_has_class(
        content_root.upcast_ref(),
        "unixnotis-popup-content-image"
    ));

    let mut missing_content = notification(9, 1, "missing");
    missing_content.attribution.badge_icon.clear();
    missing_content.attribution.desktop_id.clear();
    // Empty content and badge sources must not create placeholder image widgets
    assert!(UiState::build_content_image_widget(&missing_content, 64).is_none());
    assert!(state.build_app_icon_widget(&missing_content, 20).is_none());
    let missing_root = state.build_popup_widgets(&missing_content).root;
    assert!(!missing_root.has_css_class(hooks::popup_card::HAS_IMAGE));
    assert!(!descendant_has_class(
        missing_root.upcast_ref(),
        "unixnotis-popup-content-image"
    ));

    // A daemon-selected badge remains independent from caller image content
    missing_content.attribution.badge_icon = "dialog-information".to_string();
    let badge = state
        .build_app_icon_widget(&missing_content, 20)
        .expect("known themed badge");
    assert!(badge.paintable().is_some());

    let mut decorative = notification(10, 1, "decorative");
    decorative.image.sender_visual_role =
        unixnotis_core::NotificationVisualRole::ApplicationProvidedIcon;
    decorative.image.sender_visual = ImageData {
        width: 1,
        height: 1,
        rowstride: 4,
        has_alpha: true,
        bits_per_sample: 8,
        channels: 4,
        data: vec![255, 32, 32, 255],
    };
    let decorative_root = state.build_popup_widgets(&decorative).root;
    // Application identity art never enters the message-content lane below the body
    assert!(!descendant_has_class(
        decorative_root.upcast_ref(),
        "unixnotis-popup-sender-visual"
    ));
    assert!(!descendant_has_class(
        decorative_root.upcast_ref(),
        "unixnotis-popup-content-image"
    ));
    assert!(!decorative_root.has_css_class(hooks::popup_card::HAS_IMAGE));
}

#[gtk::test]
fn icon_source_invalidation_clears_the_dirty_marker() {
    let mut state = popup_state("org.unixnotis.PopupIconInvalidation");
    state.icon_sources_dirty.set(true);

    state.invalidate_icon_sources();

    assert!(!state.icon_sources_dirty.get());
}

#[gtk::test]
fn identical_update_rebuilds_a_row_after_icon_source_invalidation() {
    let (mut state, _command_rx) =
        popup_state_with_commands("org.unixnotis.PopupIconSourceGeneration", 1);
    let mut notification = notification(32, 1, "icon source changed");
    notification.attribution = unixnotis_core::NotificationAttribution::verified(
        "Example",
        "",
        "",
        "",
        unixnotis_core::AttributionReason::ExactSystemExecutable,
        "",
        "test:icon-source-generation".to_string(),
    );

    // Keep the miss independent of the host icon theme by providing no lookup candidates
    assert!(state.build_app_icon_widget(&notification, 20).is_none());
    let cache_key = IconResolutionKey {
        app_name: notification.app_name.clone(),
        badge_icon: notification.attribution.badge_icon.clone(),
        desktop_id: notification.attribution.desktop_id.clone(),
        claimed_theme_icon: notification.image.claimed_theme_icon.clone(),
        claimed_desktop_id: notification.image.claimed_desktop_id.clone(),
        claimed_candidates_first: notification.attribution.status
            == unixnotis_core::AttributionStatus::Unresolved,
    };
    assert!(state
        .icon_cache
        .get(&cache_key)
        .is_some_and(|entry| entry.resolved.is_none()));

    state.add_popup(notification.clone());
    let old_root = popup_root(&state, notification.id);

    // Simulate the icon monitor seeing the newly installed themed icon
    state.icon_cache.insert(
        cache_key.clone(),
        IconCacheEntry {
            resolved: Some("dialog-information".to_string()),
            cached_at: std::time::Instant::now(),
        },
    );
    state.icon_sources_dirty.set(true);
    state.update_popup(notification.clone(), true);

    let entry = state
        .popups
        .get(&notification.id)
        .expect("popup should remain active");
    let widgets = entry.widgets.as_ref().expect("visible card");
    assert_ne!(widgets.root, old_root);
    assert_eq!(widgets.icon_source_generation, 1);
    assert!(state
        .icon_cache
        .get(&cache_key)
        .is_some_and(|cached| { cached.resolved.is_none() }));
}

#[gtk::test]
fn popup_widget_tree_keeps_one_identity_grid_and_overlay_close_control() {
    let mut state = popup_state("org.unixnotis.PopupWidgetTree");
    let mut relayed = notification(12, 1, "Build finished");
    relayed.attribution = unixnotis_core::NotificationAttribution::relay(
        "Builder",
        "Sent through /usr/bin/notify-send",
        "relay:notify-send:builder".to_string(),
    );
    let root = state.build_popup_widgets(&relayed).root;
    let overlay = root
        .first_child()
        .and_downcast::<gtk::Overlay>()
        .expect("popup root should contain one overlay");
    let grid = overlay
        .child()
        .and_downcast::<gtk::Grid>()
        .expect("plain popups need only the identity grid");

    assert!(grid.has_css_class("unixnotis-popup-content-grid"));
    assert_eq!(grid.column_spacing(), 8);
    assert_eq!(grid.row_spacing(), 4);
    assert_eq!(
        grid.property::<gtk::AccessibleRole>("accessible-role"),
        gtk::AccessibleRole::Group
    );
    assert_eq!(
        descendant_class_count(root.upcast_ref(), "unixnotis-popup-application-icon-slot",),
        1,
        "one compact icon must own application identity"
    );
    assert!(descendant_has_text(
        root.upcast_ref(),
        "Command-line notification"
    ));
    assert!(descendant_has_text(root.upcast_ref(), "App label: Builder"));
    assert!(!descendant_has_class(
        grid.upcast_ref(),
        "unixnotis-popup-close"
    ));
    assert!(descendant_has_class(
        overlay.upcast_ref(),
        "unixnotis-popup-close"
    ));
}

#[gtk::test]
fn popup_display_timeout_hides_only_the_local_banner_generation() {
    let (mut state, mut command_rx) = popup_state_with_commands("org.unixnotis.PopupLocalHide", 1);
    state.config.popups.default_timeout_ms = 1;
    let (event_tx, event_rx) = async_channel::bounded(2);
    state.set_popup_event_sender(event_tx);
    let mut first = notification(31, 1, "active action");
    first.popup_hide_after_ms = 1;

    state.handle_event(UiEvent::NotificationAdded(first.clone(), true));
    assert!(state.popups.contains_key(&first.id));
    assert_materialized_and_visible_commands(&mut command_rx, first.key());

    let hidden = wait_for_ui_event(&event_rx, std::time::Duration::from_millis(500))
        .expect("display timeout should emit a local hide event");
    assert!(matches!(hidden, UiEvent::PopupHidden(key) if key == first.key()));
    assert!(
        event_rx.try_recv().is_err(),
        "one timer must emit exactly one hide event"
    );
    // A pointer event racing the fired callback must not remove an expired GLib source
    state.handle_event(UiEvent::PopupHoverChanged(first.key(), true));
    assert!(
        !state.popups[&first.id].hide_timer_is_paused(),
        "a fired timer cannot be paused or rescheduled"
    );
    state.handle_event(hidden);

    assert!(!state.popups.contains_key(&first.id));
    assert_eq!(state.hidden_popups.get(&first.id), Some(&first.generation));

    // An update for the same live generation must not resurrect its banner
    state.handle_event(UiEvent::NotificationUpdated(first.clone(), true));
    assert!(!state.popups.contains_key(&first.id));
    assert!(
        command_rx.try_recv().is_err(),
        "hidden generations must not send a fresh materialization acknowledgement"
    );

    // Closing the active record also releases the local hidden-banner marker
    state.handle_event(UiEvent::NotificationClosed(
        first.key(),
        unixnotis_core::CloseReason::DismissedByUser,
    ));
    assert!(!state.hidden_popups.contains_key(&first.id));

    // A replacement generation is a new notification lifecycle
    let replacement = notification(31, 2, "replacement action");
    state.handle_event(UiEvent::NotificationUpdated(replacement.clone(), true));
    assert!(state.popups.contains_key(&replacement.id));
    assert_eq!(
        state
            .popups
            .get(&replacement.id)
            .expect("replacement popup")
            .notification
            .generation,
        replacement.generation
    );
}

#[gtk::test]
fn hover_events_pause_and_resume_only_the_remaining_timeout() {
    let (mut state, _command_rx) =
        popup_state_with_commands("org.unixnotis.PopupHoverRemaining", 1);
    let (event_tx, _event_rx) = async_channel::bounded(4);
    state.set_popup_event_sender(event_tx);
    let mut popup = notification(32, 1, "hover timeout");
    popup.popup_hide_after_ms = 5_000;
    state.add_popup(popup.clone());

    state.handle_event(UiEvent::PopupHoverChanged(popup.key(), true));
    assert!(state.popups[&popup.id].hide_timer_is_paused());

    state.handle_event(UiEvent::PopupHoverChanged(popup.key(), false));
    assert!(!state.popups[&popup.id].hide_timer_is_paused());

    state.handle_event(UiEvent::PopupHoverChanged(popup.key(), false));
    assert!(!state.popups[&popup.id].hide_timer_is_paused());
    state.remove_popup_if_generation(popup.key());
}

#[gtk::test]
fn paused_glib_timer_stays_silent_until_the_saved_remainder_is_resumed() {
    let (mut state, _command_rx) =
        popup_state_with_commands("org.unixnotis.PopupHoverSourceLifecycle", 1);
    let (event_tx, event_rx) = async_channel::bounded(4);
    state.set_popup_event_sender(event_tx);
    let mut popup = notification(38, 1, "source lifecycle");
    popup.popup_hide_after_ms = 40;
    state.add_popup(popup.clone());

    state.handle_event(UiEvent::PopupHoverChanged(popup.key(), true));
    assert!(
        wait_for_ui_event(&event_rx, std::time::Duration::from_millis(80)).is_none(),
        "cancelled source must not hide a hovered popup"
    );

    state.handle_event(UiEvent::PopupHoverChanged(popup.key(), false));
    let hidden = wait_for_ui_event(&event_rx, std::time::Duration::from_millis(500))
        .expect("resumed remainder should emit one hide event");
    assert!(matches!(hidden, UiEvent::PopupHidden(key) if key == popup.key()));
    assert!(event_rx.try_recv().is_err());
    state.handle_event(hidden);
}

#[gtk::test]
fn reused_card_keeps_hover_until_the_current_generation_leaves() {
    let (mut state, _command_rx) =
        popup_state_with_commands("org.unixnotis.PopupHoverReplacement", 1);
    let (event_tx, event_rx) = async_channel::bounded(4);
    state.set_popup_event_sender(event_tx);
    let mut original = notification(33, 1, "original");
    original.popup_hide_after_ms = 5_000;
    state.add_popup(original.clone());
    let root = popup_root(&state, original.id);
    let motion = root
        .observe_controllers()
        .iter::<gtk::glib::Object>()
        .flatten()
        .find_map(|controller| controller.downcast::<gtk::EventControllerMotion>().ok())
        .expect("card motion controller");
    let next = || {
        wait_for_ui_event(&event_rx, std::time::Duration::from_millis(500)).expect("hover event")
    };
    motion.emit_by_name::<()>("enter", &[&0.0_f64, &0.0_f64]);
    state.handle_event(next());
    assert!(state.popups[&original.id].hide_timer_is_paused());

    // Draining GTK can also deliver unrelated icon theme changes that force a full rebuild
    state.icon_sources_dirty.set(false);
    let mut replacement = notification(33, 2, "replacement");
    replacement.popup_hide_after_ms = 7_000;
    state.update_popup(replacement.clone(), true);
    assert_eq!(root, popup_root(&state, replacement.id));
    assert!(state.popups[&replacement.id].hide_timer_is_paused());

    state.handle_event(UiEvent::PopupHoverChanged(original.key(), false));
    assert!(state.popups[&replacement.id].hide_timer_is_paused());
    motion.emit_by_name::<()>("leave", &[]);
    state.handle_event(next());
    assert!(!state.popups[&replacement.id].hide_timer_is_paused());
    state.remove_popup_if_generation(replacement.key());
}

#[gtk::test]
fn closing_a_paused_popup_removes_its_timer_state_with_the_entry() {
    let (mut state, _command_rx) = popup_state_with_commands("org.unixnotis.PopupHoverDismiss", 1);
    let (event_tx, _event_rx) = async_channel::bounded(4);
    state.set_popup_event_sender(event_tx);
    let mut popup = notification(34, 1, "dismiss paused");
    popup.popup_hide_after_ms = 5_000;
    state.add_popup(popup.clone());
    state.handle_event(UiEvent::PopupHoverChanged(popup.key(), true));
    assert!(state.popups[&popup.id].hide_timer_is_paused());

    state.handle_event(UiEvent::NotificationClosed(
        popup.key(),
        CloseReason::DismissedByUser,
    ));

    assert!(!state.popups.contains_key(&popup.id));
}

#[gtk::test]
fn disabled_hover_pause_and_click_through_leave_timers_running() {
    for (application_id, pause_on_hover, allow_click_through) in [
        ("org.unixnotis.PopupHoverDisabled", false, false),
        ("org.unixnotis.PopupHoverClickThrough", true, true),
    ] {
        let (mut state, _command_rx) = popup_state_with_commands(application_id, 1);
        state.config.popups.pause_on_hover = pause_on_hover;
        state.config.popups.allow_click_through = allow_click_through;
        let (event_tx, _event_rx) = async_channel::bounded(4);
        state.set_popup_event_sender(event_tx);
        let mut popup = notification(35, 1, "unpaused policy");
        popup.popup_hide_after_ms = 5_000;
        state.add_popup(popup.clone());
        state.handle_event(UiEvent::PopupHoverChanged(popup.key(), true));

        assert!(!state.popups[&popup.id].hide_timer_is_paused());
        state.remove_popup_if_generation(popup.key());
    }
}

#[gtk::test]
fn config_policy_change_resumes_a_popup_that_was_already_paused() {
    let (mut state, _command_rx) =
        popup_state_with_commands("org.unixnotis.PopupHoverConfigReload", 1);
    let (event_tx, _event_rx) = async_channel::bounded(4);
    state.set_popup_event_sender(event_tx);
    let mut popup = notification(39, 1, "config reload");
    popup.popup_hide_after_ms = 5_000;
    state.add_popup(popup.clone());
    state.handle_event(UiEvent::PopupHoverChanged(popup.key(), true));
    assert!(state.popups[&popup.id].hide_timer_is_paused());

    state.config.popups.allow_click_through = true;
    state.resume_ineligible_hover_pauses();

    assert!(!state.popups[&popup.id].hide_timer_is_paused());
    state.remove_popup_if_generation(popup.key());
}

#[gtk::test]
fn paused_popup_resumes_before_moving_to_hidden_backlog() {
    let (mut state, _command_rx) = popup_state_with_commands("org.unixnotis.PopupHoverBacklog", 1);
    let (event_tx, _event_rx) = async_channel::bounded(4);
    state.set_popup_event_sender(event_tx);
    let mut first = notification(36, 1, "first");
    first.popup_hide_after_ms = 5_000;
    state.add_popup(first.clone());
    state.handle_event(UiEvent::PopupHoverChanged(first.key(), true));
    assert!(state.popups[&first.id].hide_timer_is_paused());

    let mut second = notification(37, 1, "second");
    second.popup_hide_after_ms = 5_000;
    state.add_popup(second.clone());

    let backlogged = &state.popups[&first.id];
    assert!(!backlogged.is_materialized());
    assert!(!backlogged.hide_timer_is_paused());

    state.handle_event(UiEvent::PopupHoverChanged(first.key(), true));
    assert!(
        !state.popups[&first.id].hide_timer_is_paused(),
        "a backlogged card cannot receive a real pointer hover"
    );
    state.remove_popup_if_generation(first.key());
    state.remove_popup_if_generation(second.key());
}

#[gtk::test]
fn text_replacement_reuses_the_card_and_acknowledges_the_new_generation() {
    let (mut state, mut command_rx) =
        popup_state_with_commands("org.unixnotis.PopupMaterialization", 1);
    let original = notification(21, 1, "original");

    state.add_popup(original.clone());
    let original_entry = state
        .popups
        .get(&original.id)
        .expect("visible popup should be stored");
    assert!(original_entry.is_materialized());
    assert_eq!(state.visible_popups, vec![original.id]);
    let original_root = original_entry
        .widgets
        .as_ref()
        .expect("visible popup")
        .root
        .clone();
    assert!(original_root.is_visible());
    assert_materialized_and_visible_commands(&mut command_rx, original.key());

    let replacement = notification(21, 2, "replacement");
    state.update_popup(replacement.clone(), true);
    let replacement_root = popup_root(&state, replacement.id);
    assert_eq!(original_root, replacement_root);
    assert!(descendant_has_text(
        replacement_root.upcast_ref(),
        "replacement"
    ));
    assert_materialized_and_visible_commands(&mut command_rx, replacement.key());
}

#[gtk::test]
fn visible_popup_callbacks_report_each_generation_only_once() {
    let (mut state, mut command_rx) =
        popup_state_with_commands("org.unixnotis.PopupVisibleOnce", 1);
    let original = notification(24, 1, "original");
    state.add_popup(original.clone());
    assert_materialized_and_visible_commands(&mut command_rx, original.key());

    let entry = state
        .popups
        .get(&original.id)
        .expect("visible popup should be stored");
    let widgets = entry.widgets.as_ref().expect("visible popup");
    let revealer = &widgets.revealer;
    let visibility = &widgets.visibility;
    visibility.report_if_visible(revealer, &state.popup_window, &state.command_tx);
    visibility.report_if_visible(revealer, &state.popup_window, &state.command_tx);
    assert!(
        command_rx.try_recv().is_err(),
        "duplicate map and reveal callbacks must not send another acknowledgement"
    );

    let replacement = notification(24, 2, "replacement");
    state.update_popup(replacement.clone(), true);
    assert_materialized_and_visible_commands(&mut command_rx, replacement.key());
    assert!(
        command_rx.try_recv().is_err(),
        "one replacement generation should produce one visibility acknowledgement"
    );
}

#[gtk::test]
fn mapped_window_does_not_acknowledge_an_unrevealed_popup_row() {
    let (mut state, mut command_rx) = popup_state_with_commands("org.unixnotis.PopupHiddenRow", 1);
    let visible = notification(25, 1, "visible");
    state.add_popup(visible.clone());
    assert_materialized_and_visible_commands(&mut command_rx, visible.key());
    assert!(state.popup_window.is_mapped());

    let hidden_revealer = gtk::Revealer::new();
    hidden_revealer.set_child(Some(&gtk::Label::new(Some("hidden"))));
    hidden_revealer.set_reveal_child(false);
    let hidden_key = NotificationKey {
        id: 26,
        generation: 1,
    };
    let visibility = crate::ui::entry::PopupVisibilityBinding::new(hidden_key);

    visibility.report_if_visible(&hidden_revealer, &state.popup_window, &state.command_tx);

    assert!(
        command_rx.try_recv().is_err(),
        "a mapped window cannot make an unrevealed row visible"
    );
}

fn assert_materialized_and_visible_commands(
    command_rx: &mut tokio::sync::mpsc::Receiver<crate::dbus::UiCommand>,
    expected: NotificationKey,
) {
    match command_rx
        .try_recv()
        .expect("materialization acknowledgement")
    {
        crate::dbus::UiCommand::Materialized(notification) => {
            assert_eq!(notification, expected);
        }
        command => panic!("unexpected command: {command:?}"),
    }
    match command_rx.try_recv().expect("visibility acknowledgement") {
        crate::dbus::UiCommand::Visible(notification) => {
            assert_eq!(notification, expected);
        }
        command => panic!("unexpected command: {command:?}"),
    }
}

fn descendant_has_class(widget: &gtk::Widget, class_name: &str) -> bool {
    let mut child = widget.first_child();
    while let Some(current) = child {
        if current.has_css_class(class_name) || descendant_has_class(&current, class_name) {
            return true;
        }
        child = current.next_sibling();
    }
    false
}

fn descendant_class_count(widget: &gtk::Widget, class_name: &str) -> usize {
    let own = usize::from(widget.has_css_class(class_name));
    let mut count = own;
    let mut child = widget.first_child();
    while let Some(current) = child {
        count += descendant_class_count(&current, class_name);
        child = current.next_sibling();
    }
    count
}

fn descendant_has_text(widget: &gtk::Widget, expected: &str) -> bool {
    if widget
        .downcast_ref::<gtk::Label>()
        .is_some_and(|label| label.text().as_str() == expected)
    {
        return true;
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if descendant_has_text(&current, expected) {
            return true;
        }
        child = current.next_sibling();
    }
    false
}

fn popup_state(application_id: &str) -> UiState {
    popup_state_with_commands(application_id, 0).0
}

fn wait_for_ui_event(
    receiver: &async_channel::Receiver<UiEvent>,
    timeout: std::time::Duration,
) -> Option<UiEvent> {
    // Poll GTK work until the expected event arrives or the bounded deadline expires
    let Some(deadline) = std::time::Instant::now().checked_add(timeout) else {
        panic!("test timeout should fit in monotonic time");
    };
    loop {
        while gtk::glib::MainContext::default().pending() {
            gtk::glib::MainContext::default().iteration(false);
        }
        match receiver.try_recv() {
            Ok(event) => return Some(event),
            Err(async_channel::TryRecvError::Closed) => {
                panic!("UI event channel closed while waiting")
            }
            Err(async_channel::TryRecvError::Empty) => {}
        }
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            return None;
        }
        // Short parks avoid a busy loop without hiding a slow callback behind a fixed sleep
        std::thread::park_timeout(remaining.min(std::time::Duration::from_millis(1)));
    }
}

fn popup_state_with_commands(
    application_id: &str,
    max_visible: usize,
) -> (UiState, tokio::sync::mpsc::Receiver<crate::dbus::UiCommand>) {
    let mut config = Config::default();
    config.popups.max_visible = max_visible;
    crate::ui::support::popup_state(application_id, config)
}

fn notification(id: u32, generation: u64, summary: &str) -> NotificationView {
    NotificationView {
        id,
        generation,
        summary: summary.to_string(),
        attribution: unixnotis_core::NotificationAttribution::default(),
        inline_reply_policy: unixnotis_core::InlineReplyPolicy::Deny,
        ..crate::support::notification()
    }
}

#[gtk::test]
fn popup_decorations_reserve_space_outside_the_clipped_card() {
    let mut state = popup_state("org.unixnotis.PopupDecorationGeometry");
    state.config.theme.notification_corners.top_left = 12;
    let sample = notification(91, 1, "Decorated popup");
    let plain = state.build_popup_widgets(&sample);
    plain.root.set_visible(true);
    let plain_child = plain.revealer.child().expect("popup child");
    let plain_height = plain_child.measure(gtk::Orientation::Vertical, 380).1;

    state.config.theme.notification_decoration.top_height = 28;
    state.config.theme.notification_decoration.bottom_height = 10;
    let decorated = state.build_popup_widgets(&sample);
    decorated.root.set_visible(true);
    let decorated_child = decorated.revealer.child().expect("decorated child");
    assert_eq!(
        decorated_child.measure(gtk::Orientation::Vertical, 380).1 - plain_height,
        38,
        "decoration bands must be measured outside the clipped card"
    );
    let wrapper = decorated_child
        .downcast::<gtk::Box>()
        .expect("decoration wrapper");
    let top = wrapper.first_child().expect("top decoration band");
    assert!(!top.can_target(), "decorations must not accept clicks");
    assert!(
        !top.is_focusable(),
        "decorations must not enter keyboard navigation"
    );
}

#[gtk::test]
fn popup_reload_and_replacement_keep_decorations_without_restarting_visibility() {
    let (mut state, _command_rx) =
        popup_state_with_commands("org.unixnotis.PopupDecorationReload", 1);
    let sample = notification(92, 1, "Initial popup");
    state.add_popup(sample.clone());
    let revealer = state.popups[&sample.id]
        .widgets
        .as_ref()
        .expect("visible card")
        .revealer
        .clone();

    let previous = state.config.clone();
    state.config.theme.notification_corners.top_left = 12;
    state.config.theme.notification_decoration.top_height = 28;
    state.refresh_after_config_reload(&previous);
    assert_eq!(
        state.popups[&sample.id]
            .widgets
            .as_ref()
            .expect("visible card")
            .revealer,
        revealer,
        "config reload must retain the visibility binding and revealer"
    );
    let wrapper = revealer
        .child()
        .and_downcast::<gtk::Box>()
        .expect("decorated wrapper");
    assert!(wrapper.has_css_class(hooks::notification_decoration::ROOT));
    assert_eq!(
        wrapper.first_child().expect("top band").height_request(),
        28
    );

    state.update_popup(notification(92, 2, "Replacement popup"), true);
    let replacement_wrapper = revealer
        .child()
        .and_downcast::<gtk::Box>()
        .expect("replacement wrapper");
    assert!(
        replacement_wrapper.has_css_class(hooks::notification_decoration::ROOT),
        "app updates must preserve configured decorations"
    );
    assert_eq!(
        state.popup_stack.observe_children().n_items(),
        1,
        "reloading and replacing must retain one stack entry"
    );

    let previous = state.config.clone();
    state.config.theme.notification_decoration =
        unixnotis_core::NotificationDecorationConfig::default();
    state.config.theme.notification_corners = unixnotis_core::CutCorners::default();
    state.refresh_after_config_reload(&previous);
    assert_eq!(
        revealer.child().as_ref(),
        state.popups[&sample.id]
            .widgets
            .as_ref()
            .map(|widgets| widgets.root.upcast_ref::<gtk::Widget>()),
        "disabling decoration and clipping must restore the plain card"
    );
    state.remove_popup_if_generation(unixnotis_core::NotificationKey {
        id: 92,
        generation: 2,
    });
}

#[gtk::test]
fn immediate_close_detaches_the_revealer() {
    let (mut state, _command_rx) =
        popup_state_with_commands("org.unixnotis.PopupImmediateClose", 1);
    state.config.panel.reduced_motion = true;
    let popup = notification(95, 1, "instant");
    let key = popup.key();
    state.add_popup(popup);
    let revealer = state.popup_stack.first_child().expect("visible revealer");

    state.remove_popup_if_generation(key);

    assert!(revealer.parent().is_none());
    assert!(state.popup_stack.first_child().is_none());
}

#[gtk::test]
fn seed_keeps_image_storage_through_materialization() {
    let (mut state, _command_rx) = popup_state_with_commands("org.unixnotis.PopupSeedStorage", 1);
    let mut popup = notification(96, 1, "image");
    popup.image.content_image = ImageData {
        width: 1,
        height: 1,
        rowstride: 4,
        has_alpha: true,
        bits_per_sample: 8,
        channels: 4,
        data: vec![255; 4],
    };
    let pixels = popup.image.content_image.data.as_ptr();

    state.reconcile_seed(vec![popup], None);

    let entry = &state.popups[&96];
    assert!(entry.is_materialized());
    assert_eq!(entry.notification.image.content_image.data.as_ptr(), pixels);
}

#[gtk::test]
fn gate_and_disconnect_clear_stale_rows_in_order() {
    let (mut state, _command_rx) = popup_state_with_commands("org.unixnotis.PopupBatchRemoval", 1);
    state.config.panel.reduced_motion = true;
    for id in 1..=6 {
        let mut popup = notification(id, 1, "batch");
        if id % 2 == 1 {
            popup.urgency = unixnotis_core::Urgency::Critical as u8;
        }
        state.add_popup(popup);
    }

    state.control_state.dnd_enabled = true;
    state.retain_allowed_popups();
    assert_eq!(state.popup_order, [5, 3, 1]);
    assert_eq!(state.visible_popups, [5]);
    assert_eq!(state.popups.len(), 3);
    assert_eq!(state.popup_stack.observe_children().n_items(), 1);

    state.handle_event(UiEvent::Disconnected);
    assert!(state.popups.is_empty());
    assert!(state.popup_order.is_empty());
    assert!(state.visible_popups.is_empty());
    assert!(state.popup_stack.first_child().is_none());
}

#[gtk::test]
fn persistent_replacement_drops_paused_timeout() {
    let (mut state, _commands) = popup_state_with_commands("org.unixnotis.PopupPersistent", 1);
    let (sender, _events) = async_channel::bounded(4);
    state.set_popup_event_sender(sender);
    let mut first = notification(1, 1, "timed");
    first.popup_hide_after_ms = 5_000;
    state.add_popup(first.clone());
    state.pause_popup_hide(first.key());
    assert!(state.popups[&first.id].hide_timer_is_paused());

    let replacement = notification(1, 2, "persistent");
    state.update_popup(replacement.clone(), true);
    assert!(!state.popups[&replacement.id].hide_timer_is_paused());
    state.resume_popup_hide(replacement.key());
    state.pause_popup_hide(replacement.key());
    assert!(!state.popups[&replacement.id].hide_timer_is_paused());
}

#[gtk::test]
fn promotion_preserves_a_pending_timeout() {
    let (mut state, _commands) = popup_state_with_commands("org.unixnotis.PopupPromotion", 1);
    let (sender, events) = async_channel::bounded(4);
    state.set_popup_event_sender(sender);
    let mut first = notification(1, 1, "timed");
    first.popup_hide_after_ms = 1;
    state.add_popup(first.clone());
    let second = notification(2, 2, "persistent");
    state.add_popup(second.clone());
    let hidden = wait_for_ui_event(&events, std::time::Duration::from_millis(500))
        .expect("backlogged timer should finish");

    // A queued close can promote the row before the UI handles its expiry
    state.remove_popup_if_generation(second.key());
    state.pause_popup_hide(first.key());
    assert!(!state.popups[&first.id].hide_timer_is_paused());
    state.handle_event(hidden);
    assert!(!state.popups.contains_key(&first.id));
}

#[gtk::test]
fn disconnect_invalidates_pending_hide_for_reused_key() {
    let (mut state, _commands) = popup_state_with_commands("org.unixnotis.PopupReusedKey", 1);
    let (sender, events) = async_channel::bounded(4);
    state.set_popup_event_sender(sender);
    let mut first = notification(1, 1, "timed");
    first.popup_hide_after_ms = 1;
    state.add_popup(first);
    let hidden = wait_for_ui_event(&events, std::time::Duration::from_millis(500))
        .expect("first timer should finish");

    let old_sender = state.command_tx.clone();
    state.handle_event(UiEvent::Disconnected);
    let (commands, mut new_rx) = tokio::sync::mpsc::channel(4);
    state.handle_event(UiEvent::Seed {
        state: Default::default(),
        candidates: vec![notification(1, 1, "new daemon")],
        commands,
    });
    assert!(!state.command_tx.same_channel(&old_sender));
    assert!(
        matches!(new_rx.try_recv(), Ok(crate::dbus::UiCommand::Materialized(key)) if key == state.popups[&1].notification.key())
    );
    // Same-owner invalidation preserves the callbacks installed with this seed
    let new_sender = state.command_tx.clone();
    state.handle_event(UiEvent::Refresh {
        state: Default::default(),
        candidates: Vec::new(),
        active_order: vec![state.popups[&1].notification.key()],
    });
    assert!(state.command_tx.same_channel(&new_sender));
    state.handle_event(hidden);
    assert_eq!(state.popups[&1].notification.summary, "new daemon");
}

#[gtk::test]
fn locally_hidden_generation_blocks_older_add_update_and_seed() {
    let (mut state, _commands) =
        popup_state_with_commands("org.unixnotis.PopupHiddenGeneration", 1);
    let (tx, rx) = async_channel::bounded(4);
    state.set_popup_event_sender(tx);
    let mut current = notification(70, 2, "current");
    current.popup_hide_after_ms = 1;
    state.add_popup(current);
    let hide =
        wait_for_ui_event(&rx, std::time::Duration::from_millis(500)).expect("local timeout");
    state.handle_event(hide);
    let older = notification(70, 1, "older");
    state.remove_popup_if_generation(older.key());
    state.add_popup(older.clone());
    assert!(state.popups.is_empty());
    state.update_popup(older.clone(), true);
    assert!(state.popups.is_empty());
    state.reconcile_seed(vec![older], None);
    assert!(state.popups.is_empty());
    assert!(state.popup_order.is_empty());
    state.add_popup(notification(70, 3, "replacement"));
    assert_eq!(state.popups[&70].notification.generation, 3);
    assert!(state.hidden_popups.is_empty());
}

#[gtk::test]
fn reused_close_control_targets_the_current_generation() {
    let (mut state, mut commands) = popup_state_with_commands("org.unixnotis.ReuseClose", 1);
    state.add_popup(notification(11, 1, "Original"));
    let root = popup_root(&state, 11);
    let close = root
        .first_child()
        .expect("overlay")
        .last_child()
        .and_downcast::<gtk::Button>()
        .expect("close button");
    let mut next = notification(11, 2, "Changed");
    next.received_at_unix_seconds += 1;
    state.update_popup(next.clone(), true);
    assert_eq!(root, popup_root(&state, 11));
    while commands.try_recv().is_ok() {}
    close.emit_clicked();
    assert!(
        matches!(commands.try_recv(),Ok(crate::dbus::UiCommand::Dismiss(key)) if key==next.key())
    );
    next.generation += 1;
    next.card.style = Some("alert".into());
    next.card.transition = Some(unixnotis_core::PopupTransition::None);
    state.update_popup(next, true);
    assert_ne!(root, popup_root(&state, 11));
    assert!(popup_root(&state, 11).has_css_class("unixnotis-rule-alert"));
    assert_eq!(
        state.popups[&11]
            .widgets
            .as_ref()
            .expect("popup")
            .revealer
            .transition_duration(),
        0
    );
}

#[gtk::test]
fn action_changes_replace_generation_bound_callbacks() {
    let (mut state, _commands) = popup_state_with_commands("org.unixnotis.ReuseActions", 1);
    let mut item = notification(42, 1, "Ready");
    item.actions.push(unixnotis_core::Action {
        key: "default".into(),
        label: "Open".into(),
    });
    state.add_popup(item.clone());
    let root = popup_root(&state, 42);
    item.generation += 1;
    state.update_popup(item, true);
    assert_ne!(root, popup_root(&state, 42));
}

#[gtk::test]
fn overflow_reuses_only_compatible_plain_cards() {
    let (mut state, mut commands) = popup_state_with_commands("org.unixnotis.OverflowReuse", 1);
    state.config.panel.reduced_motion = true;
    let first = notification(61, 1, "First");
    state.add_popup(first.clone());
    let root = popup_root(&state, first.id);
    assert_materialized_and_visible_commands(&mut commands, first.key());
    GtkWindowExt::set_focus(&state.popup_window, gtk::Widget::NONE);
    let next = notification(62, 2, "Next");
    state.add_popup(next.clone());
    assert_eq!(root, popup_root(&state, next.id));
    assert!(descendant_has_text(root.upcast_ref(), "Next"));
    assert!(!state.popups[&first.id].is_materialized());
    assert_materialized_and_visible_commands(&mut commands, next.key());
    let close = root
        .first_child()
        .expect("popup overlay")
        .last_child()
        .and_downcast::<gtk::Button>()
        .expect("dismiss button");
    close.emit_clicked();
    assert!(
        matches!(commands.try_recv(), Ok(crate::dbus::UiCommand::Dismiss(key)) if key == next.key())
    );

    let mut different = notification(63, 3, "Action");
    different.actions.push(unixnotis_core::Action {
        key: "default".into(),
        label: "Open".into(),
    });
    state.add_popup(different);
    assert_ne!(root, popup_root(&state, 63));
}
