//! Notification server flow tests

use std::collections::HashMap;
use std::time::Duration;

use futures_util::TryStreamExt;
use tracing::Level;
use tracing_subscriber::filter::LevelFilter;
use unixnotis_core::{CloseReason, Config, CONTROL_OBJECT_PATH};
use zbus::message::Type;
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Connection, MatchRule, Message, MessageStream};

use crate::daemon::identity::{SenderMetadata, SenderMetadataStatus};
use crate::daemon::notifications::payload::{
    build_notification, NotificationInput, SenderVisualRole,
};
use crate::daemon::{DaemonState, NotificationServer};
use crate::expire::ExpirationScheduler;
use crate::store::test_support::make_notification_with_sender;
use crate::test_support::{daemon_state_for_test, daemon_state_for_test_with_config};

use super::super::test_support::notify_header_message;
use super::{WireHints, WireNotification};

fn wire_notification(summary: &str) -> WireNotification {
    WireNotification {
        app_name: "app".to_string(),
        app_icon: String::new(),
        summary: summary.to_string(),
        body: "body".to_string(),
        actions: Vec::new(),
        hints: WireHints::default(),
        expire_timeout: 0,
    }
}

async fn ingest_notify(server: &NotificationServer, input: WireNotification) -> u32 {
    let message = notify_header_message();
    let sender = server.resolve_sender(&message.header()).await;
    let completion = server.ingest_notify_deferred(input, 0, sender).await;
    if let Some(suppressed) = completion.suppressed {
        server.publish_suppressed_close(suppressed).await;
    }
    completion.id
}

#[test]
fn timed_out_sender_metadata_remains_explicitly_untrusted() {
    assert_eq!(
        super::timed_out_sender_metadata().status,
        SenderMetadataStatus::CredentialLookupTimedOut
    );
}

#[tokio::test(flavor = "current_thread")]
async fn notification_server_sound_dispatch_reports_accepted_and_blocked_outcomes() {
    use crate::system_tools::routing::use_fake_tool_bin;
    use crate::test_support::{install_fake_canberra, TempRoot};

    let root = TempRoot::new("notification-flow-sound");
    install_fake_canberra(&root);
    let _tools = use_fake_tool_bin(root.path());
    let mut config = Config::default();
    config.sound.enabled = true;
    config.sound.default_name = Some("message-new".to_string());
    let state = daemon_state_for_test_with_config(config, false, None).await;
    let scheduler = ExpirationScheduler::start(&state);
    let server = NotificationServer::new(state, scheduler);
    let notification = make_notification_with_sender("summary", ":1.test", 42, 77);

    // Check the denied case before an accepted play starts the cooldown
    assert!(!server.play_sound(&notification, false));
    assert!(server.play_sound(&notification, true));
}

async fn control_signal_stream(state: &DaemonState, member: &str) -> MessageStream {
    let receiver = Connection::session().await.expect("receiver session bus");
    let sender = state
        .connection()
        .unique_name()
        .expect("daemon connection has unique name")
        .to_string();
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(sender.as_str())
        .expect("sender")
        .path(CONTROL_OBJECT_PATH)
        .expect("path")
        .interface("com.unixnotis.Control")
        .expect("interface")
        .member(member)
        .expect("member")
        .build();
    MessageStream::for_match_rule(rule, &receiver, Some(8))
        .await
        .expect("signal stream")
}

async fn next_signal(stream: &mut MessageStream) -> Message {
    tokio::time::timeout(Duration::from_millis(500), stream.try_next())
        .await
        .expect("signal should arrive before timeout")
        .expect("signal stream should stay open")
        .expect("signal message")
}

#[tokio::test]
async fn completion_retains_identity_only_for_dropped_payloads() {
    let mut config = Config::default();
    config.inhibit.mode = unixnotis_core::InhibitMode::DropAll;
    config.sound.enabled = false;
    let state = daemon_state_for_test_with_config(config, false, None).await;
    let server = NotificationServer::new(state.clone(), ExpirationScheduler::start(&state));
    let notification = || make_notification_with_sender("summary", ":1.test", 42, 77);
    let active = state.store.lock().await.insert(notification(), 0);
    let completion = server.finish_notification_change(active).await;
    assert_eq!(completion.id, 1);
    assert_eq!(completion.suppressed, None);

    let dropped = {
        let mut store = state.store.lock().await;
        store.add_inhibitor("owner".into(), "privacy".into(), 0);
        store.insert(notification(), 0)
    };
    let completion = server.finish_notification_change(dropped).await;
    let suppressed = completion.suppressed.expect("DropAll lifecycle");
    assert_eq!(suppressed.id, completion.id);
    assert_eq!(suppressed.generation, 2);
    assert_eq!(suppressed.owner.expect("sender").pid, 42);
}

#[test]
fn log_received_notification_reports_false_when_debug_is_disabled() {
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(LevelFilter::INFO)
        .finish();

    let logged = tracing::subscriber::with_default(subscriber, || {
        NotificationServer::log_received_notification("app", "summary", "body", 0, 100)
    });

    assert!(!logged);
}

#[test]
fn log_received_notification_reports_true_when_debug_is_enabled() {
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(Level::DEBUG)
        .finish();

    let logged = tracing::subscriber::with_default(subscriber, || {
        NotificationServer::log_received_notification("app", "summary", "body", 0, 100)
    });

    assert!(logged);
}

#[test]
fn conversation_avatar_wire_image_is_stored_with_the_avatar_role_and_bound() {
    // Model the validated wire object immediately before notification flow routing
    let wire_image = super::super::wire_hints::WireImageData::from_parts(
        320,
        320,
        320 * 4,
        true,
        8,
        4,
        vec![19_u8; 320 * 320 * 4],
    )
    .expect("320x320 communication image should pass wire validation");
    // The communication role must send the wire image down the sender-visual branch
    let (content_image, sender_visual_data) = super::normalize_wire_image_for_role(
        SenderVisualRole::ConversationAvatar,
        Some(wire_image),
        None,
    );
    let notification = build_notification(NotificationInput {
        app_name: "Messages".to_string(),
        app_icon: String::new(),
        summary: "New message".to_string(),
        body: "Hello".to_string(),
        actions: Vec::new(),
        hints: HashMap::new(),
        image_data: content_image,
        sender_visual_data,
        sender_visual: None,
        sender_visual_role: SenderVisualRole::ConversationAvatar,
        sender: SenderMetadata::default(),
        attribution: unixnotis_core::NotificationAttribution::verified(
            "Messages",
            "Messages",
            "org.example.Messages",
            "messages",
            unixnotis_core::AttributionReason::ExactSystemExecutable,
            "exact system executable",
            "verified:system-app:org.example.Messages".to_string(),
        ),
        attribution_diagnostics: unixnotis_core::AttributionDiagnostics::default(),
        inline_reply_policy: unixnotis_core::InlineReplyPolicy::Deny,
        expire_timeout: 0,
    });

    assert_eq!(
        notification.image.sender_visual_role,
        unixnotis_core::NotificationVisualRole::ConversationAvatar
    );
    assert_eq!(
        (
            notification.image.sender_visual.width,
            notification.image.sender_visual.height
        ),
        (64, 64)
    );
    assert_eq!(notification.image.sender_visual.data.len(), 64 * 64 * 4);
    assert!(notification.image.content_image.data.is_empty());
}

#[tokio::test]
async fn ingest_notify_stores_notifications_and_returns_assigned_ids() {
    let state = daemon_state_for_test(false).await;
    let scheduler = ExpirationScheduler::start(&state);
    let server = NotificationServer::new(state.clone(), scheduler);
    let category = OwnedValue::try_from(Value::from("im.received")).expect("category hint");
    let hints = HashMap::from([("category".to_string(), category)]);

    let id = ingest_notify(
        &server,
        WireNotification {
            hints: hints.into(),
            ..wire_notification("summary")
        },
    )
    .await;
    let second_id = ingest_notify(&server, wire_notification("next")).await;

    let store = state.store.lock().await;
    let active = store.active_notification_view(id).expect("active view");
    assert_eq!(id, 1);
    assert_eq!(second_id, 2);
    assert_eq!(active.id, id);
    assert_eq!(active.summary, "summary");
    assert_eq!(active.category, "im.received");
}

#[tokio::test]
async fn drop_all_returns_an_id_then_emits_one_content_free_close_lifecycle() {
    let mut config = Config::default();
    config.inhibit.mode = unixnotis_core::InhibitMode::DropAll;
    let state = daemon_state_for_test_with_config(config, false, None).await;
    state
        .store
        .lock()
        .await
        .add_inhibitor("test-owner".to_string(), "privacy".to_string(), 0);
    let scheduler = ExpirationScheduler::start(&state);
    let server = NotificationServer::new(state.clone(), scheduler);
    let mut stream = control_signal_stream(&state, "NotificationClosed").await;

    let id = ingest_notify(
        &server,
        WireNotification {
            app_name: "sensitive app".to_string(),
            body: "secret body".to_string(),
            ..wire_notification("secret summary")
        },
    )
    .await;

    {
        let store = state.store.lock().await;
        assert!(store.list_active().is_empty());
        assert!(store.list_history().is_empty());
    }
    let signal = next_signal(&mut stream).await;
    let (closed_id, generation, reason) = signal
        .body()
        .deserialize::<(u32, u64, CloseReason)>()
        .expect("content-free close body");
    assert_eq!(closed_id, id);
    assert_ne!(generation, 0);
    assert_eq!(reason, CloseReason::Undefined);
}

#[tokio::test]
async fn ingest_notify_schedules_expiration_for_positive_transient_timeout() {
    let state = daemon_state_for_test(false).await;
    let scheduler = ExpirationScheduler::start(&state);
    let server = NotificationServer::new(state.clone(), scheduler);
    let mut hints = HashMap::new();
    hints.insert("transient".to_string(), OwnedValue::from(true));

    let id = ingest_notify(
        &server,
        WireNotification {
            hints: hints.into(),
            expire_timeout: 25,
            ..wire_notification("expires")
        },
    )
    .await;

    let view = state
        .store
        .lock()
        .await
        .active_notification_view(id)
        .expect("positive-timeout notification should be active initially");
    assert_eq!(view.popup_hide_after_ms, 25);

    for _ in 0..30 {
        if state
            .store
            .lock()
            .await
            .active_notification_view(id)
            .is_none()
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    panic!("notification should expire after scheduled timeout");
}

#[tokio::test]
async fn ingest_notify_expires_ordinary_positive_timeout() {
    let mut config = Config::default();
    config.sound.enabled = false;
    config.history.max_entries = 10;
    let state = daemon_state_for_test_with_config(config, false, None).await;
    let scheduler = ExpirationScheduler::start(&state);
    let server = NotificationServer::new(state.clone(), scheduler);

    let id = ingest_notify(
        &server,
        WireNotification {
            actions: vec!["default".to_string(), "View".to_string()],
            expire_timeout: 25,
            ..wire_notification("persistent action")
        },
    )
    .await;

    for _ in 0..30 {
        let store = state.store.lock().await;
        if store.active_notification_view(id).is_none() {
            let history = store.list_history();
            let archived = history
                .iter()
                .find(|notification| notification.id == id)
                .expect("expired notification should be archived");
            assert_eq!(archived.popup_hide_after_ms, 0);
            assert_eq!(archived.actions.len(), 1);
            return;
        }
        drop(store);
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    panic!("ordinary positive timeout should expire the active record");
}

#[tokio::test]
async fn default_popup_display_timeout_does_not_archive_the_active_notification() {
    let state = daemon_state_for_test(false).await;
    let scheduler = ExpirationScheduler::start(&state);
    let server = NotificationServer::new(state.clone(), scheduler);

    let id = ingest_notify(
        &server,
        WireNotification {
            actions: vec!["default".to_string(), "View".to_string()],
            expire_timeout: -1,
            ..wire_notification("keeps actions live")
        },
    )
    .await;

    tokio::time::sleep(Duration::from_millis(40)).await;
    let store = state.store.lock().await;
    let active = store
        .active_notification_view(id)
        .expect("default popup timeout must not close active storage");
    assert_eq!(active.summary, "keeps actions live");
    assert_eq!(active.actions.len(), 1);
    assert_eq!(
        active.popup_hide_after_ms,
        Config::default().popups.default_timeout_ms
    );
}

#[tokio::test]
async fn ingest_notify_emits_notification_added_signal() {
    let state = daemon_state_for_test(false).await;
    let scheduler = ExpirationScheduler::start(&state);
    let server = NotificationServer::new(state.clone(), scheduler);
    let mut stream = control_signal_stream(&state, "NotificationAdded").await;

    let id = ingest_notify(&server, wire_notification("summary")).await;

    let signal = next_signal(&mut stream).await;
    let (signal_id, generation) = signal
        .body()
        .deserialize::<(u32, u64)>()
        .expect("notification added body");
    assert_eq!(signal_id, id);
    assert_eq!(
        generation,
        state
            .store
            .lock()
            .await
            .active_notification_view(id)
            .expect("signalled notification should remain active")
            .generation
    );
}

#[tokio::test]
async fn ingest_notify_emits_control_close_for_evicted_active_notification() {
    let mut config = Config::default();
    config.sound.enabled = false;
    config.history.max_active = 1;
    let state = daemon_state_for_test_with_config(config, false, None).await;
    let scheduler = ExpirationScheduler::start(&state);
    let server = NotificationServer::new(state.clone(), scheduler);
    let mut stream = control_signal_stream(&state, "NotificationClosed").await;

    let first_id = ingest_notify(&server, wire_notification("first")).await;
    ingest_notify(&server, wire_notification("second")).await;

    let signal = next_signal(&mut stream).await;
    let (signal_id, signal_generation, reason) = signal
        .body()
        .deserialize::<(u32, u64, CloseReason)>()
        .expect("notification closed body");
    assert_eq!(signal_id, first_id);
    assert!(signal_generation > 0);
    assert_eq!(reason as u32, CloseReason::Undefined as u32);
}
