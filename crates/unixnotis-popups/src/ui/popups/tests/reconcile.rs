use crate::ui::support::popup_root;

use super::desired_seed_popups;
use crate::ui::UiState;
use unixnotis_core::{Config, ControlState, NotificationView, Urgency};

fn make_view(id: u32, urgency: Urgency, summary: &str) -> NotificationView {
    NotificationView {
        id,
        generation: u64::from(id),
        summary: summary.to_string(),
        urgency: urgency as u8,
        ..crate::support::notification()
    }
}

#[test]
fn visible_generations_are_not_recreated_from_a_reconnect_seed() {
    let mut notification = make_view(10, Urgency::Normal, "already shown");
    notification.popup_decision.delivery_stage = unixnotis_core::PopupDeliveryStage::Visible;

    let desired = desired_seed_popups(vec![notification], &ControlState::default());

    assert!(desired.is_empty());
}

#[test]
fn desired_seed_clears_all_popups_when_inhibited() {
    let state = ControlState {
        inhibited: true,
        ..ControlState::default()
    };

    let desired = desired_seed_popups(vec![make_view(1, Urgency::Critical, "critical")], &state);

    assert!(desired.is_empty());
}

#[test]
fn desired_seed_keeps_only_critical_popups_during_dnd() {
    let state = ControlState {
        dnd_enabled: true,
        ..ControlState::default()
    };

    let desired = desired_seed_popups(
        vec![
            make_view(1, Urgency::Normal, "normal"),
            make_view(2, Urgency::Critical, "critical"),
        ],
        &state,
    );

    assert_eq!(desired.len(), 1);
    assert_eq!(desired[0].id, 2);
}

#[gtk::test]
fn seed_removes_missing_rows_and_updates_changed_payloads() {
    let mut state = popup_state("org.unixnotis.PopupReconcileReplacement");
    state.add_popup(make_view(5, Urgency::Normal, "old"));
    state.add_popup(make_view(7, Urgency::Normal, "stale"));
    state.reconcile_seed(vec![make_view(5, Urgency::Normal, "new")], None);
    assert_eq!(state.popup_order, [5]);
    assert_eq!(state.popups.len(), 1);
    assert_eq!(state.popups[&5].notification.summary, "new");
}

#[gtk::test]
fn reconcile_seed_rebuilds_an_unchanged_row_after_icon_source_invalidation() {
    let mut state = popup_state("org.unixnotis.PopupReconcileIconSources");
    let notification = make_view(30, Urgency::Normal, "unchanged");

    state.add_popup(notification.clone());
    let old_root = popup_root(&state, notification.id);

    state.icon_source_generation = 1;
    state.reconcile_seed(vec![notification], None);

    let new_root = popup_root(&state, 30);
    assert_ne!(old_root, new_root);
}

#[gtk::test]
fn dirty_icons_refresh_visible_rows_once_without_building_queued_rows() {
    let mut state = popup_state("org.unixnotis.PopupReconcileQueuedIconSources");
    let visible = make_view(40, Urgency::Normal, "visible");
    let queued = make_view(41, Urgency::Normal, "queued");

    state.add_popup(visible);
    state.add_popup(queued);

    let visible_id = state
        .popups
        .iter()
        .find_map(|(id, entry)| entry.is_materialized().then_some(*id))
        .expect("one row should be materialized");
    let queued_id = state
        .popups
        .iter()
        .find_map(|(id, entry)| (!entry.is_materialized()).then_some(*id))
        .expect("one row should remain queued");
    let old_root = popup_root(&state, visible_id);
    let seed = state
        .popup_order
        .iter()
        .map(|id| {
            state
                .popups
                .get(id)
                .expect("seed row should exist")
                .notification
                .clone()
        })
        .collect::<Vec<_>>();

    state.icon_sources_dirty.set(true);
    state.reconcile_seed(seed.clone(), None);

    let refreshed_root = popup_root(&state, visible_id);
    assert_ne!(old_root, refreshed_root);
    assert!(state.popups[&queued_id].widgets.is_none());

    state.reconcile_seed(seed, None);

    let second_root = popup_root(&state, visible_id);
    assert_eq!(refreshed_root, second_root);
}

fn popup_state(application_id: &str) -> UiState {
    let mut config = Config::default();
    config.popups.max_visible = 1;
    crate::ui::support::popup_state(application_id, config).0
}

#[gtk::test]
fn invalidation_keeps_exact_live_cards_without_replaying_others() {
    let mut config = Config::default();
    config.popups.max_visible = 4;
    config.popups.pause_on_hover = true;
    let (mut state, _rx) =
        crate::ui::support::popup_state("org.unixnotis.PopupInvalidation", config);
    let (tx, _events) = async_channel::bounded(4);
    state.set_popup_event_sender(tx);
    let mut current = make_view(11, Urgency::Normal, "current");
    current.popup_hide_after_ms = 5_000;
    let replaced = make_view(12, Urgency::Normal, "replaced");
    let unseen = make_view(13, Urgency::Normal, "already shown elsewhere");
    let new = make_view(14, Urgency::Normal, "new");
    state.add_popup(current.clone());
    state.pause_popup_hide(current.key());
    state.add_popup(replaced.clone());
    state.add_popup(make_view(15, Urgency::Normal, "closed"));
    let original = popup_root(&state, current.id);
    let mut replacement_key = replaced.key();
    replacement_key.generation += 1;
    let active_order = vec![new.key(), unseen.key(), replacement_key, current.key()];
    // The candidates list omits already visible rows
    state.reconcile_seed(vec![new], Some(active_order));
    assert_eq!(state.visible_popups, [14, 11]);
    assert_eq!(popup_root(&state, 11), original);
    assert_eq!(state.popups.len(), 2);
    assert!(state.popups[&11].hide_timer_is_paused());

    state.icon_sources_dirty.set(true);
    state.reconcile_seed(Vec::new(), Some(vec![current.key()]));
    assert_ne!(popup_root(&state, 11), original);
    assert!(state.popups[&11].hide_timer_is_paused());

    state.control_state.dnd_enabled = true;
    state.reconcile_seed(Vec::new(), Some(vec![current.key()]));
    assert!(state.popups.is_empty());
}
