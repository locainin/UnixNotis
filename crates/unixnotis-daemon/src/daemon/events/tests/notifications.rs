use crate::test_support::daemon_state_for_test;
use crate::test_support::signals::{
    assert_no_signal, control_signal_stream, next_signal, notifications_signal_stream,
};
use unixnotis_core::{CloseReason, NotificationKey};

const fn key(id: u32, generation: u64) -> NotificationKey {
    NotificationKey { id, generation }
}

#[tokio::test]
async fn clear_all_without_ids_still_refreshes_cached_control_state() {
    let state = daemon_state_for_test(false).await;

    let mut invalidated = control_signal_stream(&state, "SnapshotInvalidated").await;
    let mut closed = control_signal_stream(&state, "NotificationClosed").await;
    state.publish_notifications_cleared(Vec::new()).await;
    next_signal(&mut invalidated).await;
    assert_no_signal(&mut closed).await;

    // A no-row clear still refreshes state caches so clients can recover stale views
    assert!(state
        .events
        .last_state
        .lock()
        .expect("state cache lock")
        .is_some());
    assert!(state
        .events
        .last_popup_gate
        .lock()
        .expect("popup gate cache lock")
        .is_some());
}

#[tokio::test]
async fn clear_publishes_both_close_signals_for_each_generation() {
    let state = daemon_state_for_test(false).await;
    let mut invalidated = control_signal_stream(&state, "SnapshotInvalidated").await;
    let mut control = control_signal_stream(&state, "NotificationClosed").await;
    let mut standard = notifications_signal_stream(&state, "NotificationClosed").await;

    for keys in [vec![key(99, 3)], vec![key(11, 1), key(12, 2)]] {
        state.publish_notifications_cleared(keys.clone()).await;
        next_signal(&mut invalidated).await;
        let mut closed = Vec::new();
        let mut ids = Vec::new();
        for _ in &keys {
            let (id, generation, reason) = next_signal(&mut control)
                .await
                .body()
                .deserialize::<(u32, u64, CloseReason)>()
                .expect("control close");
            assert_eq!(reason, CloseReason::DismissedByUser);
            closed.push(key(id, generation));
            let (id, reason) = next_signal(&mut standard)
                .await
                .body()
                .deserialize::<(u32, u32)>()
                .expect("freedesktop close");
            assert_eq!(reason, CloseReason::DismissedByUser as u32);
            ids.push(id);
        }
        // Fanout is concurrent, so delivery order is not part of the contract
        closed.sort_by_key(|key| key.id);
        ids.sort_unstable();
        assert_eq!(closed, keys);
        assert_eq!(ids, keys.iter().map(|key| key.id).collect::<Vec<_>>());
    }
}
