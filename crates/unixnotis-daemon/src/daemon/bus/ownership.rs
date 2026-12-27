//! D-Bus owner tracking helpers
//!
//! Provides reusable helpers for name ownership checks during startup and trial mode

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use futures_util::StreamExt;
use tracing::warn;
use zbus::fdo::DBusProxy;

use crate::daemon::DaemonState;

pub async fn wait_for_owner_state(
    dbus_proxy: &DBusProxy<'_>,
    name: zbus::names::BusName<'_>,
    expect_owner: bool,
    timeout: Duration,
) -> Result<bool> {
    let name_str = name.to_string();
    let mut stream = dbus_proxy
        .receive_name_owner_changed_with_args(&[(0, name_str.as_str())])
        .await?;
    // Re-check after subscribing to avoid missing a transition between the initial query and stream setup
    let has_owner = match dbus_proxy.name_has_owner(name.clone()).await {
        Ok(value) => value,
        Err(err) => {
            warn!(?err, "failed to query D-Bus owner state");
            false
        }
    };
    if has_owner == expect_owner {
        return Ok(true);
    }
    let deadline = tokio::time::sleep(timeout);
    tokio::pin!(deadline);

    loop {
        tokio::select! {
            () = &mut deadline => return Ok(false),
            signal = stream.next() => {
                let Some(signal) = signal else {
                    return Ok(false);
                };
                let args = signal.args()?;
                let new_owner = args
                    .new_owner()
                    .as_ref()
                    .map_or("", |name| name.as_str());
                if owner_state_matches(Some(new_owner), expect_owner) {
                    return Ok(true);
                }
            }
        }
    }
}

pub(super) fn owner_state_matches(new_owner: Option<&str>, expect_owner: bool) -> bool {
    // D-Bus signals encode release as an empty owner name, not as a missing signal
    let has_owner = new_owner.is_some_and(|name| !name.is_empty());
    has_owner == expect_owner
}

/// Own the subscription for exactly the lifetime of the running daemon
#[must_use]
pub struct ClientOwnerWatch(tokio::task::JoinHandle<()>);

impl Drop for ClientOwnerWatch {
    fn drop(&mut self) {
        // Dropping a bare JoinHandle would detach the task and retain the daemon
        self.0.abort();
    }
}

pub async fn spawn_client_owner_watch(state: Arc<DaemonState>) -> zbus::Result<ClientOwnerWatch> {
    // One owner-loss stream serves sender metadata and every client-owned domain resource
    let proxy = DBusProxy::new(state.connection()).await?;
    let mut stream = proxy.receive_name_owner_changed().await?;

    let task = tokio::spawn(async move {
        while let Some(signal) = stream.next().await {
            let args = match signal.args() {
                Ok(args) => args,
                Err(error) => {
                    warn!(?error, "failed to decode NameOwnerChanged arguments");
                    continue;
                }
            };
            if args.new_owner().is_some() {
                continue;
            }

            state.remove_disconnected_client(args.name().as_str()).await;
        }
    });

    Ok(ClientOwnerWatch(task))
}
