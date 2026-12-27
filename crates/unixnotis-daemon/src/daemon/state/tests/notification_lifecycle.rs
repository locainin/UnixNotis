use unixnotis_core::{CloseReason, Config};

use crate::expire::{ExpirationCommand, ExpirationScheduler};
use crate::test_support::{
    daemon_state_for_test, daemon_state_for_test_with_config, next_cancel_key, notification,
};

#[tokio::test]
async fn generation_dismiss_removes_matching_history_without_canceling_timer() {
    let mut config = Config::default();
    config.history.max_entries = 10;
    let state = daemon_state_for_test_with_config(config, false, None).await;
    let (scheduler, mut receiver) = ExpirationScheduler::channel_for_test();
    state.set_scheduler(scheduler);
    let key = {
        let mut store = state.store.lock().await;
        let inserted = store.insert(notification("history"), 0);
        let key = inserted.active_notification().key();
        store.close(key.id, CloseReason::Expired);
        key
    };

    state
        .dismiss_generation(key)
        .await
        .expect("matching history generation dismiss should succeed");

    assert!(receiver.try_recv().is_err());
    assert!(state
        .store
        .lock()
        .await
        .list_history()
        .into_iter()
        .all(|view| view.key() != key));
}

#[tokio::test]
async fn generation_dismiss_rejects_a_missing_notification() {
    let state = daemon_state_for_test(false).await;
    let (scheduler, mut receiver) = ExpirationScheduler::channel_for_test();
    state.set_scheduler(scheduler);

    state
        .dismiss_generation(unixnotis_core::NotificationKey {
            id: 999,
            generation: 1,
        })
        .await
        .expect_err("missing generation dismiss should fail");

    assert!(receiver.try_recv().is_err());
}

#[tokio::test]
async fn generation_safe_dismiss_keeps_replacement_and_its_timer() {
    let state = daemon_state_for_test(false).await;
    let (scheduler, mut receiver) = ExpirationScheduler::channel_for_test();
    state.set_scheduler(scheduler);
    let (id, original) = {
        let mut store = state.store.lock().await;
        let original = store
            .insert(notification("original"), 0)
            .active_notification();
        let id = original.id;
        let replacement = store.insert(notification("replacement"), id);
        assert!(replacement.replaced);
        (id, original)
    };

    let removed = state
        .dismiss_replied_if_current(id, &original)
        .await
        .expect("stale generation dismiss should remain a no-op");

    assert!(!removed);
    assert!(receiver.try_recv().is_err());
    let active = state
        .store
        .lock()
        .await
        .active_notification_view(id)
        .expect("replacement should remain active");
    assert_eq!(active.summary, "replacement");
}

#[tokio::test]
async fn generation_safe_panel_dismiss_rejects_a_stale_same_id_generation() {
    let state = daemon_state_for_test(false).await;
    let (scheduler, mut receiver) = ExpirationScheduler::channel_for_test();
    state.set_scheduler(scheduler);
    let (stale_key, replacement_key) = {
        let mut store = state.store.lock().await;
        let original = store
            .insert(notification("original"), 0)
            .active_notification();
        let replacement = store
            .insert(notification("replacement"), original.id)
            .active_notification();
        (original.key(), replacement.key())
    };

    state
        .dismiss_generation(stale_key)
        .await
        .expect_err("stale generation dismiss should fail");

    assert!(receiver.try_recv().is_err());
    assert_eq!(
        state
            .store
            .lock()
            .await
            .active_notification_view(replacement_key.id)
            .expect("replacement should remain active")
            .key(),
        replacement_key
    );
}

#[tokio::test]
async fn generation_safe_panel_dismiss_removes_and_cancels_the_current_generation() {
    let state = daemon_state_for_test(false).await;
    let (scheduler, mut receiver) = ExpirationScheduler::channel_for_test();
    state.set_scheduler(scheduler);
    let key = state
        .store
        .lock()
        .await
        .insert(notification("current"), 0)
        .active_notification()
        .key();

    state
        .dismiss_generation(key)
        .await
        .expect("current generation dismiss should succeed");

    assert_eq!(next_cancel_key(&mut receiver), key);
    assert!(state
        .store
        .lock()
        .await
        .active_notification_view(key.id)
        .is_none());
}

#[tokio::test]
async fn action_dismissal_removes_only_the_current_active_generation() {
    let state = daemon_state_for_test(false).await;
    let (scheduler, mut receiver) = ExpirationScheduler::channel_for_test();
    state.set_scheduler(scheduler);
    let target = state
        .store
        .lock()
        .await
        .insert(notification("action"), 0)
        .active_notification();

    assert!(state
        .dismiss_actioned_if_current(target.id, &target)
        .await
        .expect("action dismissal should succeed"));
    assert_eq!(next_cancel_key(&mut receiver), target.key());
    let store = state.store.lock().await;
    assert!(store.active_notification_view(target.id).is_none());
    assert!(store.list_history().is_empty());
}

#[tokio::test]
async fn action_dismissal_keeps_a_same_id_replacement() {
    let state = daemon_state_for_test(false).await;
    let (scheduler, mut receiver) = ExpirationScheduler::channel_for_test();
    state.set_scheduler(scheduler);
    let (id, original) = {
        let mut store = state.store.lock().await;
        let original = store
            .insert(notification("original"), 0)
            .active_notification();
        let replacement = store.insert(notification("replacement"), original.id);
        assert!(replacement.replaced);
        (original.id, original)
    };

    assert!(!state
        .dismiss_actioned_if_current(id, &original)
        .await
        .expect("stale action dismissal should be a no-op"));
    assert!(receiver.try_recv().is_err());
    assert_eq!(
        state
            .store
            .lock()
            .await
            .active_notification_view(id)
            .expect("replacement should remain active")
            .summary,
        "replacement"
    );
}

#[tokio::test]
async fn close_notification_removes_active_notification_and_cancels_timer() {
    let state = daemon_state_for_test(false).await;
    let (scheduler, mut receiver) = ExpirationScheduler::channel_for_test();
    state.set_scheduler(scheduler);
    let key = {
        let mut store = state.store.lock().await;
        store
            .insert(notification("close"), 0)
            .active_notification()
            .key()
    };

    state
        .close_notification(key.id, CloseReason::ClosedByCall)
        .await
        .expect("close should succeed");

    assert_eq!(next_cancel_key(&mut receiver), key);
    assert!(state
        .store
        .lock()
        .await
        .active_notification_view(key.id)
        .is_none());
}

#[tokio::test]
async fn close_notification_missing_id_is_noop() {
    let state = daemon_state_for_test(false).await;
    let (scheduler, mut receiver) = ExpirationScheduler::channel_for_test();
    state.set_scheduler(scheduler);

    state
        .close_notification(777, CloseReason::ClosedByCall)
        .await
        .expect("missing close should succeed");

    assert!(receiver.try_recv().is_err());
}

#[tokio::test]
async fn immediate_eviction_never_schedules_expiration() {
    let mut config = Config::default();
    config.history.max_active = 0;
    let state = daemon_state_for_test_with_config(config, false, None).await;
    let (scheduler, mut receiver) = ExpirationScheduler::channel_for_test();
    let mut row = notification("immediate eviction");
    row.expire_timeout = 5000;

    let outcome = state
        .commit_notification_generation(row, 0, &scheduler)
        .await;

    assert_eq!(outcome.evicted, [outcome.active_notification().key()]);
    assert!(receiver.try_recv().is_err());
}

#[tokio::test]
async fn untimed_commits_cancel_only_a_replaced_timer() {
    let state = daemon_state_for_test(false).await;
    let (scheduler, mut receiver) = ExpirationScheduler::channel_for_test();
    let first = state
        .commit_notification_generation(notification("untimed"), 0, &scheduler)
        .await;
    let id = first.active_notification().id;
    assert!(receiver.try_recv().is_err(), "fresh ID has no prior timer");

    let mut timed = notification("timed replacement");
    timed.expire_timeout = 5000;
    let timed = state
        .commit_notification_generation(timed, id, &scheduler)
        .await;
    assert!(timed.replaced);
    let ExpirationCommand::Schedule { ticket } = receiver.try_recv().expect("schedule") else {
        panic!("expected replacement timer");
    };
    assert_eq!(ticket.generation, timed.active_notification().generation);

    let last = state
        .commit_notification_generation(notification("untimed again"), id, &scheduler)
        .await;
    assert_eq!(
        next_cancel_key(&mut receiver),
        last.active_notification().key()
    );
    assert!(state.store.lock().await.expire_if_current(ticket).is_none());
}
