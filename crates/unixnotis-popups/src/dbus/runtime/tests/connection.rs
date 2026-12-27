use unixnotis_core::{ControlState, NotificationView, CONTROL_API_VERSION, CONTROL_OBJECT_PATH};
use zbus::Connection;

use super::super::connection::owner_proxy;

struct Control {
    version: u32,
    state: ControlState,
    candidate: NotificationView,
}

#[zbus::interface(name = "com.unixnotis.Control")]
impl Control {
    fn get_state(&self) -> ControlState {
        self.state.clone()
    }

    fn list_popup_candidates(&self) -> Vec<NotificationView> {
        vec![self.candidate.clone()]
    }

    fn mark_popups_ready(&self) -> zbus::fdo::Result<()> {
        Err(zbus::fdo::Error::Failed(format!(
            "version {} not ready",
            self.version
        )))
    }

    fn get_api_version(&self) -> u32 {
        self.version
    }
}

async fn version_service(version: u32) -> Connection {
    // Use only unique names so the test never claims the daemon's service name
    zbus::connection::Builder::session()
        .expect("session bus")
        .serve_at(
            CONTROL_OBJECT_PATH,
            Control {
                version,
                state: ControlState::default(),
                candidate: crate::support::notification(),
            },
        )
        .expect("version interface")
        .build()
        .await
        .expect("version service")
}

#[tokio::test]
async fn each_owner_must_pass_its_own_version_check() {
    let client = Connection::session().await.expect("client connection");
    let first = version_service(CONTROL_API_VERSION).await;
    let second = version_service(CONTROL_API_VERSION + 1).await;
    let owner = first.unique_name().expect("first owner").as_str();
    let replacement = second.unique_name().expect("replacement owner").as_str();
    let proxy = owner_proxy(&client, owner)
        .await
        .expect("compatible daemon");
    assert_eq!(proxy.inner().destination().as_str(), owner);
    assert!(owner_proxy(&client, replacement).await.is_err());
}

#[tokio::test]
async fn failed_readiness_retires_queued_replies_and_resets_gtk() {
    use super::super::generation::{run_owner_generation, GenerationExit, PopupGenerationContext};
    use crate::dbus::{
        backoff::{Backoff, RetryLog},
        UiCommand, UiEvent,
    };
    use tokio::sync::{oneshot, watch};
    let client = Connection::session().await.expect("client");
    let service = version_service(CONTROL_API_VERSION).await;
    let owner = service.unique_name().expect("owner").as_str();
    let proxy = owner_proxy(&client, owner)
        .await
        .expect("compatible daemon");
    let mut changes = proxy
        .inner()
        .receive_owner_changed()
        .await
        .expect("owner watch");
    let (events, rx) = async_channel::bounded(4);
    let (gtk, mut ready) = watch::channel(false);
    let (_stop, mut stop) = watch::channel(false);
    let mut backoff = Backoff::new(1, 2);
    let mut log = RetryLog::new(std::time::Duration::from_secs(1));
    let context = PopupGenerationContext::new(
        &mut changes,
        &events,
        &mut backoff,
        &mut log,
        &mut ready,
        &mut stop,
    );
    let (outcome, mut result) = oneshot::channel();
    // Simulate GTK queuing a reply before the daemon accepts readiness
    let gtk_handshake = async {
        let UiEvent::Seed {
            commands: tx,
            candidates,
            ..
        } = rx.recv().await.expect("seed event")
        else {
            panic!("missing initial seed");
        };
        tx.try_send(UiCommand::Reply {
            id: candidates[0].id,
            generation: candidates[0].generation,
            text: "Draft".into(),
            outcome,
        })
        .expect("queue reply");
        gtk.send(true).expect("signal GTK readiness");
        tx
    };
    let (exit, tx) = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        tokio::join!(run_owner_generation(&proxy, owner, context), gtk_handshake)
    })
    .await
    .expect("readiness attempt timed out");
    assert!(matches!(exit, GenerationExit::Retry));
    assert!(tx.is_closed(), "stale callback still has a live receiver");
    assert!(result.try_recv().expect("reply result").is_err());
    assert!(matches!(rx.try_recv(), Ok(UiEvent::Disconnected)));
}
