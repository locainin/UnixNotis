use std::time::{Duration, Instant};

use unixnotis_core::{CloseReason, Config, PopupAdmissionView};

use crate::store::test_support::{make_notification, make_store_with_limits};
use crate::store::NotificationStore;

#[test]
fn popup_candidate_pairs_rule_suppression_with_replacement_generation() {
    let mut store = make_store_with_limits(10, 10);
    let original = store
        .insert(make_notification("allowed"), 0)
        .active_notification();
    let mut suppressed = make_notification("rule suppressed");
    suppressed.suppress_popup = true;
    let replacement = store.insert(suppressed, original.id).active_notification();

    let candidate = store
        .popup_candidate(original.id)
        .expect("replacement should remain an active popup candidate");

    assert_eq!(candidate.notification.generation, replacement.generation);
    assert_eq!(candidate.notification.summary, "rule suppressed");
    assert_eq!(candidate.admission, PopupAdmissionView::Rule);
}

#[test]
fn popup_candidate_pairs_dnd_suppression_with_replacement_generation() {
    let mut store = make_store_with_limits(10, 10);
    let original = store
        .insert(make_notification("allowed"), 0)
        .active_notification();
    store.set_dnd(true);
    let replacement = store
        .insert(make_notification("dnd suppressed"), original.id)
        .active_notification();

    let candidate = store
        .popup_candidate(original.id)
        .expect("replacement should remain active during DND");

    assert_eq!(candidate.notification.generation, replacement.generation);
    assert_eq!(candidate.notification.summary, "dnd suppressed");
    assert_eq!(candidate.admission, PopupAdmissionView::Dnd);
}

#[test]
fn notification_diagnostics_preserve_arrival_state_after_runtime_state_changes() {
    let mut store = make_store_with_limits(10, 10);
    let visible = store
        .insert(make_notification("visible"), 0)
        .active_notification();
    let unavailable = store
        .notification_diagnostics(visible.id, &unixnotis_core::UiHealth::default())
        .expect("active notification diagnostics");

    assert_eq!(
        unavailable.popup_admission,
        PopupAdmissionView::RendererUnavailable
    );
    assert!(!unavailable.renderer_process_running);
    assert!(!unavailable.renderer_ready);

    store.set_dnd(true);
    let dnd_suppressed = store
        .insert(make_notification("DND suppressed"), 0)
        .active_notification();
    store.set_dnd(false);
    let ready = unixnotis_core::UiHealth {
        popups_process_running: true,
        popups_ready: true,
        ..unixnotis_core::UiHealth::default()
    };
    let suppressed = store
        .notification_diagnostics(dnd_suppressed.id, &ready)
        .expect("DND diagnostics");

    assert_eq!(suppressed.popup_admission, PopupAdmissionView::Dnd);
    assert!(!suppressed.renderer_process_running);
    assert!(!suppressed.renderer_ready);
}

#[test]
fn notification_diagnostics_require_both_renderer_process_and_readiness() {
    let mut store = make_store_with_limits(10, 10);
    for (process_running, ready, expected) in [
        (false, false, PopupAdmissionView::RendererUnavailable),
        (true, false, PopupAdmissionView::RendererUnavailable),
        (false, true, PopupAdmissionView::RendererUnavailable),
        (true, true, PopupAdmissionView::Show),
    ] {
        let health = unixnotis_core::UiHealth {
            popups_process_running: process_running,
            popups_ready: ready,
            ..unixnotis_core::UiHealth::default()
        };
        let visible = store
            .insert(make_notification("visible"), 0)
            .active_notification();
        store.record_popup_commit_environment(
            visible.key(),
            crate::store::PopupAdmission::Show,
            &health,
            0,
        );
        let diagnostics = store
            .notification_diagnostics(visible.id, &unixnotis_core::UiHealth::default())
            .expect("active notification diagnostics");

        assert_eq!(
            diagnostics.popup_admission, expected,
            "process_running={process_running}, ready={ready}"
        );
    }
}

#[test]
fn popup_diagnostics_keep_the_readiness_revision_sampled_at_commit() {
    let mut store = make_store_with_limits(10, 10);
    let health = unixnotis_core::UiHealth {
        popups_process_running: true,
        popups_ready: true,
        revision: 17,
        ..unixnotis_core::UiHealth::default()
    };
    let notification = store
        .insert_with_ui_health(make_notification("revision"), 0, &health)
        .active_notification();

    let diagnostics = store
        .notification_diagnostics(notification.id, &unixnotis_core::UiHealth::default())
        .expect("notification diagnostics");

    assert_eq!(diagnostics.renderer_health_revision, 17);
}

#[test]
fn disabled_popups_are_recorded_when_max_visible_is_zero() {
    let mut config = Config::default();
    config.popups.max_visible = 0;
    let mut store = NotificationStore::new(config);
    let notification = store
        .insert(make_notification("disabled"), 0)
        .active_notification();
    let ready = unixnotis_core::UiHealth {
        popups_process_running: true,
        popups_ready: true,
        ..unixnotis_core::UiHealth::default()
    };
    store.record_popup_commit_environment(
        notification.key(),
        crate::store::PopupAdmission::Show,
        &ready,
        0,
    );

    let diagnostics = store
        .notification_diagnostics(notification.id, &ready)
        .expect("disabled popup diagnostics");

    assert_eq!(
        diagnostics.popup_admission,
        PopupAdmissionView::RendererDisabled
    );
    assert_eq!(diagnostics.configured_max_visible, 0);
}

#[test]
fn archived_notification_keeps_its_arrival_popup_explanation() {
    let mut store = make_store_with_limits(10, 10);
    store.set_dnd(true);
    let notification = store
        .insert(make_notification("archived DND"), 0)
        .active_notification();
    store.close(notification.id, CloseReason::Expired);
    store.set_dnd(false);

    let diagnostics = store
        .notification_diagnostics(notification.id, &unixnotis_core::UiHealth::default())
        .expect("history diagnostics should remain available");

    assert_eq!(diagnostics.generation, notification.generation);
    assert_eq!(diagnostics.popup_admission, PopupAdmissionView::Dnd);
}

#[test]
fn popup_delivery_stage_advances_for_fetch_and_render_acknowledgement() {
    let mut store = make_store_with_limits(10, 10);
    let notification = store
        .insert(make_notification("delivery"), 0)
        .active_notification();
    let ready = unixnotis_core::UiHealth {
        popups_process_running: true,
        popups_ready: true,
        ..unixnotis_core::UiHealth::default()
    };
    store.record_popup_commit_environment(
        notification.key(),
        crate::store::PopupAdmission::Show,
        &ready,
        0,
    );

    let candidate = store
        .popup_candidate(notification.id)
        .expect("admitted popup candidate");
    assert_eq!(candidate.admission, PopupAdmissionView::Show);
    assert_eq!(
        store
            .notification_diagnostics(notification.id, &ready)
            .expect("fetched diagnostics")
            .delivery_stage,
        unixnotis_core::PopupDeliveryStage::RendererFetched
    );

    assert_eq!(
        store.record_popup_delivery_stage(
            notification.key(),
            unixnotis_core::PopupDeliveryStage::Visible,
        ),
        crate::store::DeliveryStageUpdate::Advanced
    );
    assert_eq!(
        store
            .notification_diagnostics(notification.id, &ready)
            .expect("rendered diagnostics")
            .delivery_stage,
        unixnotis_core::PopupDeliveryStage::Visible
    );
}

#[test]
fn visible_popup_candidate_cannot_be_fetched_again_after_reconnect() {
    let mut store = make_store_with_limits(10, 10);
    let notification = store
        .insert(make_notification("visible once"), 0)
        .active_notification();

    assert!(store.popup_candidate(notification.id).is_some());
    assert_eq!(
        store.record_popup_delivery_stage(
            notification.key(),
            unixnotis_core::PopupDeliveryStage::Visible,
        ),
        crate::store::DeliveryStageUpdate::Advanced
    );
    assert!(
        store.popup_candidate(notification.id).is_none(),
        "visible generations stay active for panel actions but cannot re-enter popups"
    );
}

#[test]
fn delivery_stage_never_moves_backward() {
    let mut store = make_store_with_limits(10, 10);
    let notification = store
        .insert(make_notification("delivery"), 0)
        .active_notification();

    assert_eq!(
        store.record_popup_delivery_stage(
            notification.key(),
            unixnotis_core::PopupDeliveryStage::Visible,
        ),
        crate::store::DeliveryStageUpdate::Advanced
    );
    assert_eq!(
        store.record_popup_delivery_stage(
            notification.key(),
            unixnotis_core::PopupDeliveryStage::RendererFetched,
        ),
        crate::store::DeliveryStageUpdate::AlreadyAtOrBeyond
    );

    assert_eq!(
        store
            .notification_diagnostics(notification.id, &unixnotis_core::UiHealth::default())
            .expect("delivery diagnostics")
            .delivery_stage,
        unixnotis_core::PopupDeliveryStage::Visible,
        "later duplicate fetches must not regress delivery history"
    );
}

#[test]
fn duplicate_popup_stage_acknowledgement_is_idempotent() {
    let mut store = make_store_with_limits(10, 10);
    let notification = store
        .insert(make_notification("delivery"), 0)
        .active_notification();

    assert_eq!(
        store.record_popup_delivery_stage(
            notification.key(),
            unixnotis_core::PopupDeliveryStage::Visible,
        ),
        crate::store::DeliveryStageUpdate::Advanced
    );
    assert_eq!(
        store.record_popup_delivery_stage(
            notification.key(),
            unixnotis_core::PopupDeliveryStage::Visible,
        ),
        crate::store::DeliveryStageUpdate::AlreadyAtOrBeyond,
        "a retained generation must accept a duplicate renderer callback"
    );
}

#[test]
fn popup_stage_acknowledgement_rejects_a_missing_generation() {
    let mut store = make_store_with_limits(10, 10);
    let original = store
        .insert(make_notification("original"), 0)
        .active_notification();
    let _replacement = store
        .insert(make_notification("replacement"), original.id)
        .active_notification();

    assert_eq!(
        store.record_popup_delivery_stage(
            original.key(),
            unixnotis_core::PopupDeliveryStage::Visible,
        ),
        crate::store::DeliveryStageUpdate::MissingGeneration,
        "a stale generation must remain distinct from an idempotent current callback"
    );
}

#[test]
fn popup_candidate_list_requires_policy_and_arrival_decision_to_allow_rendering() {
    let mut store = make_store_with_limits(10, 10);
    let ready = unixnotis_core::UiHealth {
        popups_process_running: true,
        popups_ready: true,
        ..unixnotis_core::UiHealth::default()
    };

    let mut rule_suppressed = make_notification("persistent suppression");
    rule_suppressed.suppress_popup = true;
    let rule_suppressed = store.insert(rule_suppressed, 0).active_notification();
    store.record_popup_commit_environment(
        rule_suppressed.key(),
        crate::store::PopupAdmission::Show,
        &ready,
        0,
    );

    let arrival_suppressed = store
        .insert(make_notification("arrival suppression"), 0)
        .active_notification();
    store.record_popup_commit_environment(
        arrival_suppressed.key(),
        crate::store::PopupAdmission::Suppressed(crate::store::PopupSuppressionReason::Rule),
        &ready,
        0,
    );

    let admitted = store
        .insert(make_notification("admitted"), 0)
        .active_notification();
    store.record_popup_commit_environment(
        admitted.key(),
        crate::store::PopupAdmission::Show,
        &ready,
        0,
    );

    let candidates = store.list_popup_candidates();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].key(), admitted.key());
}

#[test]
fn visible_popup_generations_are_not_seeded_after_renderer_reconnect() {
    let mut store = make_store_with_limits(10, 10);
    let notification = store
        .insert(make_notification("already visible"), 0)
        .active_notification();

    assert_eq!(store.list_popup_candidates().len(), 1);
    assert_eq!(
        store.record_popup_delivery_stage(
            notification.key(),
            unixnotis_core::PopupDeliveryStage::Visible,
        ),
        crate::store::DeliveryStageUpdate::Advanced
    );

    // The active panel row remains available, but a restarted popup renderer
    // must not receive a generation that already reached the visible stage
    assert_eq!(store.list_popup_candidates().len(), 0);
    assert_eq!(store.list_active().len(), 1);
}

#[test]
fn materialized_but_not_visible_popup_remains_eligible_for_reconnect_seed() {
    let mut store = make_store_with_limits(10, 10);
    let notification = store
        .insert(make_notification("overflow"), 0)
        .active_notification();

    assert_eq!(
        store.record_popup_delivery_stage(
            notification.key(),
            unixnotis_core::PopupDeliveryStage::Materialized,
        ),
        crate::store::DeliveryStageUpdate::Advanced
    );
    assert_eq!(store.list_popup_candidates().len(), 1);
}

#[test]
fn popup_renderer_outage_does_not_restart_an_expired_admission_deadline() {
    let mut store = make_store_with_limits(10, 10);
    let notification = store
        .insert(make_notification("renderer unavailable"), 0)
        .active_notification();
    let unavailable = unixnotis_core::UiHealth::default();
    let admitted_at = Instant::now()
        .checked_sub(Duration::from_millis(51))
        .expect("test admission instant should be representable");
    store.record_popup_commit_environment_at(
        notification.key(),
        crate::store::PopupAdmission::Show,
        &unavailable,
        50,
        admitted_at,
    );

    assert!(
        store.list_popup_candidates().is_empty(),
        "an expired popup must not be seeded after renderer recovery"
    );
    assert!(
        store.popup_candidate(notification.id).is_none(),
        "an expired popup must not receive a fresh timeout"
    );
    assert_eq!(
        store.list_active().len(),
        1,
        "popup expiration must not destroy the active notification"
    );
}

#[test]
fn popup_materialization_returns_only_the_remaining_admission_time() {
    let mut store = make_store_with_limits(10, 10);
    let notification = store
        .insert(make_notification("remaining deadline"), 0)
        .active_notification();
    let admitted_at = Instant::now()
        .checked_sub(Duration::from_millis(25))
        .expect("test admission instant should be representable");
    store.record_popup_commit_environment_at(
        notification.key(),
        crate::store::PopupAdmission::Show,
        &unixnotis_core::UiHealth::default(),
        100,
        admitted_at,
    );

    let candidate = store
        .popup_candidate(notification.id)
        .expect("unexpired popup candidate");
    assert!(
        (1..=75).contains(&candidate.notification.popup_hide_after_ms),
        "materialization must return the remaining timeout"
    );
}

#[test]
fn popup_deadline_is_expired_at_the_exact_admission_boundary() {
    let mut store = make_store_with_limits(10, 10);
    let notification = store
        .insert(make_notification("exact deadline"), 0)
        .active_notification();
    let deadline = Instant::now();
    let state = store
        .popup_states
        .get_mut(&notification.key())
        .expect("popup state");
    state.deadline = Some(deadline);

    assert_eq!(
        state.remaining_ms(
            deadline
                .checked_sub(Duration::from_nanos(1))
                .expect("before deadline")
        ),
        Some(1)
    );
    assert_eq!(state.remaining_ms(deadline), None);
}

#[test]
fn popup_materialization_keeps_zero_as_the_no_automatic_hide_value() {
    let mut store = make_store_with_limits(10, 10);
    let notification = store
        .insert(make_notification("no automatic hide"), 0)
        .active_notification();
    store.record_popup_commit_environment_at(
        notification.key(),
        crate::store::PopupAdmission::Show,
        &unixnotis_core::UiHealth::default(),
        0,
        Instant::now(),
    );

    let candidate = store
        .popup_candidate(notification.id)
        .expect("indefinite popup should remain eligible");
    assert_eq!(candidate.notification.popup_hide_after_ms, 0);
}

#[test]
fn popup_deadline_overflow_becomes_indefinite_instead_of_immediate() {
    let mut store = make_store_with_limits(10, 10);
    let notification = store
        .insert(make_notification("overflow-safe deadline"), 0)
        .active_notification();
    store.record_popup_commit_environment_at(
        notification.key(),
        crate::store::PopupAdmission::Show,
        &unixnotis_core::UiHealth::default(),
        u64::MAX,
        Instant::now(),
    );

    let timing = &store.popup_states[&notification.key()];
    assert!(timing.remaining_ms(Instant::now()).is_some());
    assert!(
        timing
            .deadline
            .is_none_or(|deadline| deadline > Instant::now()),
        "a representable large timer must remain in the future"
    );
}

#[test]
fn popup_states_are_pruned_after_their_active_and_history_generations_are_removed() {
    let mut store = make_store_with_limits(10, 10);
    let notification = store
        .insert(make_notification("retained"), 0)
        .active_notification();

    assert!(store.popup_states.contains_key(&notification.key()));
    store.close(notification.id, CloseReason::Expired);
    assert!(store.popup_states.contains_key(&notification.key()));

    store.clear_history();
    assert!(store.popup_states.is_empty());
}

#[test]
fn action_dismissal_prunes_the_removed_generation_popup_decision() {
    let mut store = make_store_with_limits(10, 10);
    let notification = store
        .insert(make_notification("actioned"), 0)
        .active_notification();

    assert!(store.popup_states.contains_key(&notification.key()));
    assert!(store.dismiss_active_if_current(notification.id, &notification));
    assert!(store.popup_states.is_empty());
}

#[test]
fn clearing_history_preserves_active_popup_state() {
    let mut store = make_store_with_limits(1, 1);
    store.insert(make_notification("archived"), 0);
    let active = store
        .insert(make_notification("active"), 0)
        .active_notification();

    store.clear_history();

    assert_eq!(store.popup_states.len(), 1);
    assert!(store.popup_candidate(active.id).is_some());
}

#[test]
fn popup_replacement_discards_the_prior_generation_timing_at_commit() {
    let mut store = make_store_with_limits(10, 10);
    let original = store
        .insert(make_notification("original"), 0)
        .active_notification();
    let replacement = store
        .insert(make_notification("replacement"), original.id)
        .active_notification();

    let retained_for_id = store
        .popup_states
        .keys()
        .filter(|key| key.id == original.id)
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(retained_for_id, [replacement.key()]);
    assert!(!store.popup_states.contains_key(&original.key()));
}

#[test]
fn capacity_eviction_keeps_popup_state_only_for_retained_rows() {
    for (max_active, max_history) in [(1, 0), (1, 1), (0, 0), (0, 1)] {
        let mut store = make_store_with_limits(max_active, max_history);
        for _ in 0..4 {
            store.insert(make_notification("burst"), 0);
        }

        let retained = store.list_active().into_iter().chain(store.list_history());
        assert_eq!(store.popup_states.len(), max_active + max_history);
        for row in retained {
            assert!(store.popup_states.contains_key(&row.key()));
        }
    }
}
