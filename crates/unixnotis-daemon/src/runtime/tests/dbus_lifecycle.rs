use std::collections::HashMap;
use std::time::{Duration, Instant};

use clap::Parser;
use futures_util::StreamExt;
use unixnotis_core::{ControlProxy, NotificationsProxy, CONTROL_BUS_NAME, NOTIFICATIONS_BUS_NAME};
use zbus::fdo::DBusProxy;
use zbus::message::Type;
use zbus::names::BusName;
use zbus::zvariant::OwnedValue;
use zbus::{Connection, ConnectionBuilder, MatchRule, MessageStream};

use super::super::run_with_builder;
use crate::cli::Args;
use unixnotis_core::Config;

#[path = "dbus_lifecycle/private_bus.rs"]
mod private_bus;

use private_bus::PrivateBus;

async fn connect(address: &str) -> Connection {
    ConnectionBuilder::address(address)
        .expect("parse private broker address")
        .build()
        .await
        .expect("connect to private broker")
}

fn spawn_daemon(
    bus: &PrivateBus,
    run_seconds: u64,
    trusted_sender: Option<String>,
) -> tokio::task::JoinHandle<anyhow::Result<()>> {
    // Each private broker gets its own profile, including builds launched from a real desktop
    let startup = Config::load_default_at(bus.config_path()).expect("load test profile");
    let address = bus.address.clone();
    tokio::spawn(async move {
        let args = Args::try_parse_from([
            "unixnotis-daemon",
            "--run-seconds",
            &run_seconds.to_string(),
        ])
        .expect("parse bounded daemon command");
        let builder = zbus::connection::Builder::address(address.as_str())
            .expect("parse daemon broker address");
        Box::pin(run_with_builder(&args, startup, builder, trusted_sender)).await
    })
}

async fn owner(dbus: &DBusProxy<'_>, name: &'static str) -> Option<String> {
    let name = BusName::try_from(name).expect("static bus name");
    dbus.get_name_owner(name)
        .await
        .ok()
        .map(|owner| owner.to_string())
}

async fn wait_for_both_owners(connection: &Connection) -> (String, String) {
    let dbus = DBusProxy::new(connection)
        .await
        .expect("create broker proxy");
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let (Some(notifications), Some(control)) = (
                owner(&dbus, NOTIFICATIONS_BUS_NAME).await,
                owner(&dbus, CONTROL_BUS_NAME).await,
            ) {
                return (notifications, control);
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("daemon should acquire both names")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn startup_publishes_both_names_with_one_ready_owner() {
    let bus = PrivateBus::start();
    let client = connect(&bus.address).await;
    let daemon = spawn_daemon(&bus, 1, None);

    let (notifications_owner, control_owner) = wait_for_both_owners(&client).await;
    assert_eq!(
        notifications_owner, control_owner,
        "both service names must belong to the ready daemon connection"
    );
    let notifications = NotificationsProxy::new(&client)
        .await
        .expect("create notifications proxy");
    let capabilities_started = Instant::now();
    tokio::time::timeout(Duration::from_secs(2), notifications.get_capabilities())
        .await
        .expect("GetCapabilities must be bounded")
        .expect("GetCapabilities must succeed");
    assert!(
        capabilities_started.elapsed() < Duration::from_millis(500),
        "GetCapabilities exceeded the shared-runner latency budget"
    );
    let information_started = Instant::now();
    let server = tokio::time::timeout(
        Duration::from_secs(2),
        notifications.get_server_information(),
    )
    .await
    .expect("GetServerInformation must be bounded")
    .expect("GetServerInformation must succeed");
    assert_eq!(server.0, "UnixNotis");
    assert!(
        information_started.elapsed() < Duration::from_millis(500),
        "GetServerInformation exceeded the shared-runner latency budget"
    );

    let cold_started = Instant::now();
    tokio::time::timeout(
        Duration::from_secs(2),
        notifications.notify(
            "Lifecycle test",
            0,
            "",
            "Cold notification",
            "First attribution lookup",
            Vec::new(),
            HashMap::new(),
            1_000,
        ),
    )
    .await
    .expect("cold Notify must be bounded")
    .expect("cold Notify must succeed");
    assert!(
        cold_started.elapsed() < Duration::from_secs(1),
        "cold Notify exceeded the shared-runner latency budget"
    );
    let warm_started = Instant::now();
    tokio::time::timeout(
        Duration::from_secs(2),
        notifications.notify(
            "Lifecycle test",
            0,
            "",
            "Warm notification",
            "Cached sender metadata",
            Vec::new(),
            HashMap::new(),
            1_000,
        ),
    )
    .await
    .expect("warm Notify must be bounded")
    .expect("warm Notify must succeed");
    assert!(
        warm_started.elapsed() < Duration::from_millis(500),
        "warm Notify exceeded the shared-runner latency budget"
    );

    let control = ControlProxy::new(&client)
        .await
        .expect("create control proxy");
    tokio::time::timeout(Duration::from_secs(2), control.get_state())
        .await
        .expect("GetState must be bounded")
        .expect("GetState must succeed");
    daemon
        .await
        .expect("join daemon task")
        .expect("bounded daemon run");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn private_session_bus_accepts_full_notification_view_after_added_signal() {
    let bus = PrivateBus::start();
    let client = connect(&bus.address).await;
    let trusted_sender = client
        .unique_name()
        .expect("private session bus assigns a unique client name")
        .to_string();
    let daemon = spawn_daemon(&bus, 3, Some(trusted_sender));
    let owners_before = wait_for_both_owners(&client).await;
    let control = ControlProxy::new(&client)
        .await
        .expect("create control proxy");
    let mut added = control
        .receive_notification_added()
        .await
        .expect("subscribe before sending notification");
    let notifications = NotificationsProxy::new(&client)
        .await
        .expect("create notifications proxy");

    let id = notifications
        .notify(
            "Private bus wire test",
            0,
            "",
            "Complete notification view",
            "The private bus must accept the nested enum payload",
            Vec::new(),
            HashMap::from([("urgency".to_string(), OwnedValue::from(2_u8))]),
            2_000,
        )
        .await
        .expect("Notify should return an assigned id");
    let signal = tokio::time::timeout(Duration::from_secs(2), added.next())
        .await
        .expect("NotificationAdded must arrive promptly")
        .expect("NotificationAdded stream must remain open");
    let signal_args = signal.args().expect("decode NotificationAdded arguments");
    assert_eq!(*signal_args.id(), id);

    // This is the exact authorized pull that previously exposed an invalid D-Bus body
    let views = control
        .get_active_notification(id)
        .await
        .expect("GetActiveNotification must return a valid D-Bus body");
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].id, id);
    assert_eq!(views[0].summary, "Complete notification view");
    assert_eq!(views[0].urgency, 2);
    let popup_candidates = control
        .list_popup_candidates()
        .await
        .expect("ListPopupCandidates must return a valid D-Bus body");
    assert_eq!(popup_candidates.len(), 1);
    assert_eq!(popup_candidates[0].id, id);
    assert!(
        !daemon.is_finished(),
        "serializing NotificationView must not disconnect the daemon"
    );
    assert_eq!(wait_for_both_owners(&client).await, owners_before);

    daemon
        .await
        .expect("join daemon task")
        .expect("bounded daemon run");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn live_rule_edit_changes_new_arrivals_without_replacing_the_owner_or_queue() {
    let bus = PrivateBus::start();
    let client = connect(&bus.address).await;
    let sender = client.unique_name().expect("client name").to_string();
    let daemon = spawn_daemon(&bus, 4, Some(sender));
    let owners = wait_for_both_owners(&client).await;
    let control = ControlProxy::new(&client).await.expect("control");
    let notifications = NotificationsProxy::new(&client)
        .await
        .expect("notifications");
    let send = |id| {
        notifications.notify(
            "Config test",
            id,
            "",
            "Build",
            "",
            Vec::new(),
            HashMap::from([("urgency".to_string(), OwnedValue::from(1_u8))]),
            0,
        )
    };
    let original = send(0).await.expect("notify before save");
    let before = control
        .get_active_notification(original)
        .await
        .expect("get original");
    assert_eq!(before[0].urgency, 1);

    std::fs::write(
        bus.config_path(),
        "[[rules]]\nsummary = 'Build'\nforce_urgency = 'critical'\nsilent = true",
    )
    .expect("save rule");
    // Replace one probe until the debounced reload becomes observable on the bus
    tokio::time::timeout(Duration::from_secs(2), async {
        let mut probe = 0;
        loop {
            tokio::time::sleep(Duration::from_millis(60)).await;
            probe = send(probe).await.expect("notify after save");
            let view = control
                .get_active_notification(probe)
                .await
                .expect("get new arrival");
            if view[0].urgency == 2 {
                break;
            }
        }
    })
    .await
    .expect("rule applied without restart");
    let after = control
        .get_active_notification(original)
        .await
        .expect("get original after edit");
    assert_eq!(after[0].generation, before[0].generation);
    assert_eq!(after[0].urgency, 1);
    assert_eq!(wait_for_both_owners(&client).await, owners);
    daemon.await.expect("join daemon").expect("bounded run");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn drop_all_notify_reply_precedes_its_notification_closed_signal_on_the_bus() {
    let bus = PrivateBus::start();
    let client = connect(&bus.address).await;
    let trusted_sender = client
        .unique_name()
        .expect("private session bus assigns a unique client name")
        .to_string();
    std::fs::write(bus.config_path(), "[inhibit]\nmode = 'drop_all'")
        .expect("set inhibitor policy");
    let daemon = spawn_daemon(&bus, 3, Some(trusted_sender));
    let (notifications_owner, _control_owner) = wait_for_both_owners(&client).await;
    let control = ControlProxy::new(&client)
        .await
        .expect("create control proxy");
    control
        .inhibit("DropAll ordering test", 0)
        .await
        .expect("activate DropAll inhibitor");

    let close_rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(notifications_owner.as_str())
        .expect("notification daemon sender")
        .path("/org/freedesktop/Notifications")
        .expect("notification object path")
        .interface("org.freedesktop.Notifications")
        .expect("notification interface")
        .member("NotificationClosed")
        .expect("notification close member")
        .build();
    let mut closed = MessageStream::for_match_rule(close_rule, &client, Some(4))
        .await
        .expect("subscribe to freedesktop close signals before Notify");
    let payload = (
        "DropAll wire test",
        0_u32,
        "",
        "discarded summary",
        "discarded body",
        Vec::<String>::new(),
        HashMap::<String, OwnedValue>::new(),
        0_i32,
    );

    let reply = client
        .call_method(
            Some(NOTIFICATIONS_BUS_NAME),
            "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"),
            "Notify",
            &payload,
        )
        .await
        .expect("DropAll Notify should return a method reply");
    let id = reply.body().deserialize::<u32>().expect("notification id");
    let close = tokio::time::timeout(Duration::from_secs(2), closed.next())
        .await
        .expect("NotificationClosed should arrive promptly")
        .expect("NotificationClosed stream should remain open")
        .expect("NotificationClosed message should decode");
    let (closed_id, reason) = close
        .body()
        .deserialize::<(u32, u32)>()
        .expect("freedesktop close arguments");

    assert_eq!(closed_id, id);
    assert_eq!(reason, unixnotis_core::CloseReason::Undefined as u32);
    assert!(
        reply.recv_position() < close.recv_position(),
        "Notify reply must cross the bus before NotificationClosed"
    );

    daemon
        .await
        .expect("join daemon task")
        .expect("bounded daemon run");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn session_bus_loss_makes_the_daemon_exit_with_failure() {
    let mut bus = PrivateBus::start();
    let client = connect(&bus.address).await;
    let daemon = spawn_daemon(&bus, 30, None);
    let _owners = wait_for_both_owners(&client).await;

    bus.terminate();
    let result = tokio::time::timeout(Duration::from_secs(8), daemon)
        .await
        .expect("daemon must notice session bus loss")
        .expect("join daemon task");
    assert!(
        result.is_err(),
        "session bus loss must return a daemon failure"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn notification_during_health_probing_keeps_daemon_generation_alive() {
    let bus = PrivateBus::start();
    let client = connect(&bus.address).await;
    let daemon = spawn_daemon(&bus, 4, None);
    let owners_before = wait_for_both_owners(&client).await;
    let notifications = NotificationsProxy::new(&client)
        .await
        .expect("create notifications proxy");

    // Cross the first one-second health interval before committing the notification
    tokio::time::sleep(Duration::from_millis(1_100)).await;
    let id = notifications
        .notify(
            "Health overlap test",
            0,
            "",
            "Notification during probe",
            "The daemon generation must remain alive",
            Vec::new(),
            HashMap::new(),
            3_000,
        )
        .await
        .expect("Notify should return an assigned id");
    assert_ne!(id, 0);

    tokio::time::sleep(Duration::from_millis(1_100)).await;
    assert!(
        !daemon.is_finished(),
        "one healthy probe interval must not retire the daemon generation"
    );
    let owners_after = wait_for_both_owners(&client).await;
    assert_eq!(owners_after, owners_before);

    daemon
        .await
        .expect("join daemon task")
        .expect("bounded daemon run");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn competing_notification_owner_prevents_control_publication() {
    let bus = PrivateBus::start();
    let competitor = connect(&bus.address).await;
    competitor
        .request_name(NOTIFICATIONS_BUS_NAME)
        .await
        .expect("competitor owns notification name");
    let observer = connect(&bus.address).await;
    let daemon = spawn_daemon(&bus, 5, None);

    let result = tokio::time::timeout(Duration::from_secs(10), daemon)
        .await
        .expect("competing owner should fail startup promptly")
        .expect("join daemon task");
    let error = result.expect_err("competing notification owner must fail startup");
    assert!(
        error
            .to_string()
            .contains("already owned and unavailable to this process"),
        "unexpected competing-owner error: {error:#}"
    );
    let dbus = DBusProxy::new(&observer)
        .await
        .expect("create observer proxy");
    assert!(
        owner(&dbus, CONTROL_BUS_NAME).await.is_none(),
        "control readiness must never publish after notification ownership fails"
    );
}
