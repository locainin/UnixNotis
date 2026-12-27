use super::support::*;

#[test]
fn max_entries_zero_drops_history_on_close() {
    let mut store = make_store_with_limits(10, 0);
    let outcome = store.insert(make_notification("first"), 0);

    store.close(outcome.active_notification().id, CloseReason::Expired);

    assert_eq!(store.history_len(), 0);
}

#[test]
fn default_history_keeps_active_actions_without_archiving_lifecycle_removals() {
    let mut config = Config::default();
    config.history.max_active = 1;
    let mut store = NotificationStore::new(config);

    let mut with_action = make_notification("active action");
    with_action.actions.push(unixnotis_core::Action {
        key: "default".to_string(),
        label: "Open".to_string(),
    });
    let first = store.insert(with_action, 0);
    let active_view = store
        .active_notification_view(first.active_notification().id)
        .expect("default inbox should retain active notification actions");
    assert_eq!(active_view.actions.len(), 1);

    let second = store.insert(make_notification("capacity"), 0);
    assert_eq!(second.evicted.len(), 1);
    assert_eq!(store.history_len(), 0);

    store.close(second.active_notification().id, CloseReason::ClosedByCall);
    assert_eq!(store.history_len(), 0);

    let expiring = store.insert(make_notification("expiration"), 0);
    let ticket = store
        .set_expiration(
            &expiring.active_notification(),
            Some(std::time::Instant::now()),
        )
        .expect("expiration ticket should be created");
    assert!(store.expire_if_current(ticket).is_some());
    assert_eq!(store.history_len(), 0);
}

#[test]
fn history_eviction_keeps_most_recent_entries() {
    let mut store = make_store_with_limits(0, 2);
    store.insert(make_notification("first"), 0);
    store.insert(make_notification("second"), 0);
    store.insert(make_notification("third"), 0);

    let history = store.list_history();

    assert_eq!(history.len(), 2);
    assert_eq!(history[0].summary, "third");
    assert_eq!(history[1].summary, "second");
}

#[test]
fn history_reinsert_replaces_existing_order_entry() {
    let mut store = make_store_with_limits(0, 10);
    let first = store.insert(make_notification("first"), 0);
    let mut replacement = make_notification("replacement");
    replacement.id = first.active_notification().id;

    store.push_history(&Arc::new(replacement), CloseReason::Expired);

    let history = store.list_history();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].id, first.active_notification().id);
    assert_eq!(history[0].summary, "replacement");
}

#[test]
fn transient_close_obeys_the_history_policy() {
    for (enabled, expected) in [(false, 0), (true, 1)] {
        let mut config = Config::default();
        config.history.transient_to_history = enabled;
        config.history.max_entries = 10;
        let mut store = NotificationStore::new(config);
        let mut notification = make_notification("transient");
        notification.is_transient = true;
        let outcome = store.insert(notification, 0);

        store.close(outcome.active_notification().id, CloseReason::Expired);

        assert_eq!(store.history_len(), expected);
    }
}

#[test]
fn clear_history_removes_archived_notifications() {
    let mut store = make_store_with_limits(10, 10);
    let first = store.insert(make_notification("first"), 0);
    store.close(first.active_notification().id, CloseReason::Expired);

    store.clear_history();

    assert_eq!(store.history_len(), 0);
    assert!(store.list_history().is_empty());
}

#[test]
fn history_generation_checks_and_removal_require_the_exact_commit_key() {
    let mut store = make_store_with_limits(10, 10);
    let notification = store
        .insert(make_notification("archived"), 0)
        .active_notification();
    let current = notification.key();
    let stale = unixnotis_core::NotificationKey {
        id: current.id,
        generation: current.generation.saturating_add(1),
    };
    store.close(current.id, CloseReason::Expired);

    assert!(store.history.contains_generation(current));
    assert!(!store.history.contains_generation(stale));
    assert!(store.history.remove_generation(stale).is_none());
    assert!(store.history.contains_generation(current));

    let removed = store
        .history
        .remove_generation(current)
        .expect("current generation should be removable");
    assert_eq!(removed.key(), current);
    assert!(!store.history.contains_generation(current));
}

#[test]
fn reload_retires_only_displaced_history_and_its_popup_decisions() {
    let mut store = make_store_with_limits(10, 4);
    for summary in ["old", "middle", "new"] {
        let row = store
            .insert(make_notification(summary), 0)
            .active_notification();
        store.close(row.id, CloseReason::Expired);
    }
    let live = store
        .insert(make_notification("active"), 0)
        .active_notification();
    let mut config = Config::default();
    config.history.max_entries = 1;
    config.history.max_active = 0;
    assert!(store.apply_config(config));
    assert_eq!(store.history_len(), 1);
    assert_eq!(store.list_history()[0].summary, "new");
    assert_eq!(store.popup_states.len(), 2);
    assert!(store.is_active_notification_generation(live.id, &live));
    assert!(store.popup_states.contains_key(&live.key()));
    assert!(store.apply_config(Config::default()));
    assert_eq!(store.history_len(), 0);
    assert_eq!(store.popup_states.len(), 1);
}
