use std::time::Duration;

use super::{delay_until_recheck, DndExpirationScheduler, MAX_CLOCK_RECHECK};
use crate::test_support::daemon_state_for_test;

#[test]
fn delay_until_recheck_returns_zero_for_due_and_past_deadlines() {
    assert_eq!(delay_until_recheck(100, 100), Duration::ZERO);
    assert_eq!(delay_until_recheck(101, 100), Duration::ZERO);
}

#[test]
fn delay_until_recheck_caps_long_waits_for_wall_clock_changes() {
    assert_eq!(delay_until_recheck(100, 110), Duration::from_secs(10));
    assert_eq!(delay_until_recheck(100, 10_000), MAX_CLOCK_RECHECK);
}

#[tokio::test]
async fn scheduler_disables_dnd_when_the_current_deadline_is_due() {
    let state = daemon_state_for_test(false).await;
    let expires_at = jiff::Timestamp::now().as_second();
    {
        let mut store = state.store.lock().await;
        store.set_dnd_until(expires_at);
    }
    let scheduler = DndExpirationScheduler::start(&state);
    state.set_dnd_scheduler(scheduler.clone());

    scheduler.schedule(Some(expires_at));

    tokio::time::timeout(Duration::from_millis(500), async {
        loop {
            if !state.store.lock().await.dnd_enabled() {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("due DND deadline should be processed promptly");
    assert_eq!(state.store.lock().await.dnd_expires_at(), None);
}

#[tokio::test]
async fn scheduler_releases_daemon_state() {
    let state = daemon_state_for_test(false).await;
    let weak = std::sync::Arc::downgrade(&state);
    state.set_dnd_scheduler(DndExpirationScheduler::start(&state));

    drop(state);

    assert!(weak.upgrade().is_none());
}

#[tokio::test]
async fn new_deadline_interrupts_a_failed_expiration_retry() {
    use crate::store::NotificationStore;
    use crate::test_support::TempRoot;

    let state = daemon_state_for_test(false).await;
    let root = TempRoot::new("dnd-expiration-retry");
    let blocker = root.join("unixnotis");
    std::fs::write(&blocker, "not a directory").expect("block persistence");
    let mut store = NotificationStore::new_with_state_dir(
        unixnotis_core::Config::default(),
        root.path().to_owned(),
    );
    let first = store.set_dnd_until(100);
    *state.store.lock().await = store;
    let scheduler = DndExpirationScheduler::start(&state);
    state.set_dnd_scheduler(scheduler.clone());
    scheduler.schedule(Some(100));

    // The failed expiry must roll back before the replacement is submitted
    tokio::time::timeout(Duration::from_secs(1), async {
        loop {
            let snapshot = state.store.lock().await.set_dnd_until(100);
            assert!(!snapshot.changed);
            if snapshot.revision > first.revision {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("failed expiration rolled back");

    std::fs::remove_file(blocker).expect("restore persistence");
    state.store.lock().await.set_dnd_until(101);
    scheduler.schedule(Some(101));
    tokio::time::timeout(Duration::from_secs(1), async {
        while state.store.lock().await.dnd_enabled() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("new deadline must bypass the old retry delay");
}
