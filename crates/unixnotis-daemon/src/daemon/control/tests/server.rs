use chrono::Utc;
use unixnotis_core::{CloseReason, Config};
use zbus::Message;

use super::super::ControlServer;
use crate::expire::ExpirationScheduler;
use crate::test_support::{
    daemon_state_for_test, daemon_state_for_test_with_config, daemon_state_for_test_with_owner,
    next_cancel_key, notification,
};

fn control_header_message(method: &str) -> Message {
    Message::method("/com/unixnotis/Control", method)
        .expect("method builder")
        .interface("com.unixnotis.Control")
        .expect("interface")
        .sender(":1.4242")
        .expect("sender")
        .build(&())
        .expect("message")
}

#[tokio::test]
async fn drain_active_notifications_returns_ids_and_cancels_expirations() {
    let state = daemon_state_for_test(false).await;
    let (scheduler, mut receiver) = ExpirationScheduler::channel_for_test();
    state.set_scheduler(scheduler);
    let server = ControlServer::new(state.clone());
    let keys = {
        let mut store = state.store.lock().await;
        let first = store
            .insert(notification("first"), 0)
            .active_notification()
            .key();
        let second = store
            .insert(notification("second"), 0)
            .active_notification()
            .key();
        vec![second, first]
    };

    let drained = server.drain_active_notifications().await;

    assert_eq!(drained, keys);
    assert_eq!(next_cancel_key(&mut receiver), keys[0]);
    assert_eq!(next_cancel_key(&mut receiver), keys[1]);
    assert!(state.store.lock().await.list_active().is_empty());
}

#[tokio::test]
async fn clear_saved_history_removes_archived_notifications() {
    let mut config = Config::default();
    config.history.max_entries = 10;
    let state = daemon_state_for_test_with_config(config, false, None).await;
    let server = ControlServer::new(state.clone());
    let id = {
        let mut store = state.store.lock().await;
        let id = store
            .insert(notification("history"), 0)
            .active_notification()
            .id;
        store.close(id, CloseReason::Undefined);
        id
    };
    assert!(state
        .store
        .lock()
        .await
        .list_history()
        .into_iter()
        .any(|view| view.id == id));

    server.clear_saved_history().await;

    assert!(state
        .store
        .lock()
        .await
        .list_history()
        .into_iter()
        .all(|view| view.id != id));
}

#[tokio::test]
async fn panel_command_availability_fails_after_ready_owner_disconnects() {
    let state = daemon_state_for_test(false).await;
    state.set_center_process_running(true);
    state.set_panel_ready(":1.20", true);
    let server = ControlServer::new(state.clone());
    assert!(server.ensure_panel_available().is_ok());

    state.remove_disconnected_client(":1.20").await;

    let error = server
        .ensure_panel_available()
        .expect_err("panel command should fail without a ready center owner");
    assert!(error.to_string().contains("unavailable"));
}

#[tokio::test]
async fn clear_all_rejects_unauthorized_sender_before_mutating_state() {
    let state = daemon_state_for_test(false).await;
    let server = ControlServer::new(state.clone());
    {
        let mut store = state.store.lock().await;
        store.insert(notification("active"), 0);
    }
    let message = control_header_message("ClearAll");

    server
        .clear_all(message.header())
        .await
        .expect_err("unauthorized clear all should fail");

    assert_eq!(state.store.lock().await.list_active().len(), 1);
}

#[tokio::test]
async fn authorized_snapshot_is_one_store_consistent_read() {
    let mut config = Config::default();
    config.history.max_entries = 10;
    let state = daemon_state_for_test_with_config(config, false, Some(":1.4242")).await;
    let server = ControlServer::new(state.clone());
    {
        let mut store = state.store.lock().await;
        store.insert(notification("active"), 0);
        let history_id = store
            .insert(notification("history"), 0)
            .active_notification()
            .id;
        store.close(history_id, CloseReason::Undefined);
    }

    let message = control_header_message("GetSnapshot");
    let snapshot = server
        .get_snapshot(message.header())
        .await
        .expect("pre-authorized control owner can read a snapshot");

    assert_eq!(snapshot.active.len(), 1);
    assert_eq!(snapshot.history.len(), 1);
    assert_eq!(snapshot.state.history_count, 1);
}

#[tokio::test]
async fn authorized_clear_all_removes_active_and_history_together() {
    let state = daemon_state_for_test_with_owner(false, Some(":1.4242")).await;
    let server = ControlServer::new(state.clone());
    {
        let mut store = state.store.lock().await;
        store.insert(notification("active"), 0);
        let history_id = store
            .insert(notification("history"), 0)
            .active_notification()
            .id;
        store.close(history_id, CloseReason::Undefined);
    }

    let message = control_header_message("ClearAll");
    server
        .clear_all(message.header())
        .await
        .expect("pre-authorized control owner can clear all");

    let store = state.store.lock().await;
    assert!(store.list_active().is_empty());
    assert!(store.list_history().is_empty());
}

#[tokio::test]
async fn clear_active_rejects_unauthorized_sender_before_mutating_state() {
    let state = daemon_state_for_test(false).await;
    let server = ControlServer::new(state.clone());
    {
        let mut store = state.store.lock().await;
        store.insert(notification("active"), 0);
    }
    let message = control_header_message("ClearActive");

    server
        .clear_active(message.header())
        .await
        .expect_err("unauthorized clear active should fail");

    assert_eq!(state.store.lock().await.list_active().len(), 1);
}

#[tokio::test]
async fn clear_history_rejects_unauthorized_sender_before_mutating_state() {
    let mut config = Config::default();
    config.history.max_entries = 10;
    let state = daemon_state_for_test_with_config(config, false, None).await;
    let server = ControlServer::new(state.clone());
    let id = {
        let mut store = state.store.lock().await;
        let id = store
            .insert(notification("history"), 0)
            .active_notification()
            .id;
        store.close(id, CloseReason::Undefined);
        id
    };
    let message = control_header_message("ClearHistory");

    server
        .clear_history(message.header())
        .await
        .expect_err("unauthorized clear history should fail");

    assert!(state
        .store
        .lock()
        .await
        .list_history()
        .into_iter()
        .any(|view| view.id == id));
}

#[tokio::test]
async fn generation_dismiss_rejects_unauthorized_sender_before_mutating_state() {
    let state = daemon_state_for_test(false).await;
    let key = state
        .store
        .lock()
        .await
        .insert(notification("protected generation"), 0)
        .active_notification()
        .key();
    let server = ControlServer::new(state.clone());
    let message = control_header_message("DismissGeneration");

    server
        .dismiss_generation(key.id, key.generation, message.header())
        .await
        .expect_err("unauthorized generation dismiss should fail");

    assert_eq!(
        state
            .store
            .lock()
            .await
            .active_notification_view(key.id)
            .expect("unauthorized dismiss must preserve the notification")
            .key(),
        key
    );
}

#[tokio::test]
async fn generation_action_rejects_unauthorized_sender_before_validation() {
    let state = daemon_state_for_test(false).await;
    let server = ControlServer::new(state);
    let message = control_header_message("InvokeActionGeneration");

    server
        .invoke_action_generation(7, 11, "default", false, message.header())
        .await
        .expect_err("unauthorized generation action should fail");
}

#[tokio::test]
async fn late_popup_acknowledgement_leaves_replacement_untouched() {
    let state = daemon_state_for_test_with_owner(false, Some(":1.4242")).await;
    let key = {
        let mut store = state.store.lock().await;
        let key = store
            .insert(notification("original"), 0)
            .active_notification()
            .key();
        store.insert(notification("replacement"), key.id);
        key
    };
    let server = ControlServer::new(state.clone());
    let message = control_header_message("MarkPopupVisible");
    server
        .mark_popup_generation_stage(
            key,
            unixnotis_core::PopupDeliveryStage::Visible,
            "MarkPopupVisible",
            &message.header(),
        )
        .await
        .expect("a late renderer acknowledgement needs no retry");

    assert_ne!(
        state
            .store
            .lock()
            .await
            .notification_diagnostics(key.id, &unixnotis_core::UiHealth::default())
            .expect("replacement should remain available")
            .delivery_stage,
        unixnotis_core::PopupDeliveryStage::Visible
    );
}

#[tokio::test]
async fn popup_render_acknowledgement_rejects_unauthorized_sender() {
    let state = daemon_state_for_test(false).await;
    let key = state
        .store
        .lock()
        .await
        .insert(notification("render acknowledgement"), 0)
        .active_notification()
        .key();
    let server = ControlServer::new(state.clone());
    let message = control_header_message("MarkPopupVisible");

    server
        .mark_popup_generation_stage(
            key,
            unixnotis_core::PopupDeliveryStage::Visible,
            "MarkPopupVisible",
            &message.header(),
        )
        .await
        .expect_err("unauthorized visibility acknowledgement should fail");

    assert_ne!(
        state
            .store
            .lock()
            .await
            .notification_diagnostics(key.id, &unixnotis_core::UiHealth::default())
            .expect("notification diagnostics should remain available")
            .delivery_stage,
        unixnotis_core::PopupDeliveryStage::Visible
    );
}

#[tokio::test]
async fn timed_dnd_rejects_unauthorized_sender_before_mutating_state() {
    let state = daemon_state_for_test(false).await;
    let server = ControlServer::new(state.clone());
    let message = control_header_message("SetDndUntil");

    server
        .set_dnd_until(Utc::now().timestamp() + 600, message.header())
        .await
        .expect_err("unauthorized timed DND should fail");

    assert!(!state.store.lock().await.dnd_enabled());
}

#[tokio::test]
async fn inline_reply_rejects_unauthorized_sender_before_live_state_lookup() {
    let state = daemon_state_for_test(false).await;
    let server = ControlServer::new(state);
    let message = control_header_message("ReplyNotification");

    server
        .reply_notification(7, 1, "private text", message.header())
        .await
        .expect_err("unauthorized inline reply should fail");
}
