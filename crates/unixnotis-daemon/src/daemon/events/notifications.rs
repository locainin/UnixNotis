//! Notification add, update, close, eviction, and bulk-clear fanout

use futures_util::stream::{self, StreamExt};
use tracing::warn;
use unixnotis_core::{CloseReason, NotificationKey};

use crate::daemon::{ControlServer, DaemonState, NotificationServer, NotificationSignalMode};

use super::publisher::{record_first_error, DaemonEventPublisher};

const CLEAR_ALL_CONCURRENCY: usize = 64;

impl DaemonState {
    pub(crate) async fn publish_notification_closed(
        &self,
        key: NotificationKey,
        reason: CloseReason,
    ) -> zbus::Result<()> {
        self.publish_close_and_state(key, reason, true).await
    }

    pub(in crate::daemon) async fn publish_notification_dismissed(
        &self,
        key: NotificationKey,
        removed_active: bool,
    ) -> zbus::Result<()> {
        self.publish_close_and_state(key, CloseReason::DismissedByUser, removed_active)
            .await
    }

    async fn publish_close_and_state(
        &self,
        key: NotificationKey,
        reason: CloseReason,
        publish_freedesktop: bool,
    ) -> zbus::Result<()> {
        // Refresh state even when a close signal failed, retaining the earliest error
        let closed = self
            .events
            .notification_closed(key, reason, publish_freedesktop)
            .await;
        closed.and(self.publish_state_changed().await)
    }

    pub(in crate::daemon) async fn publish_notification_change(
        &self,
        mode: NotificationSignalMode,
        key: NotificationKey,
        replaced: bool,
    ) -> zbus::Result<()> {
        self.events.notification_change(mode, key, replaced).await
    }

    pub(in crate::daemon) async fn publish_evicted_notifications(
        &self,
        keys: &[NotificationKey],
    ) -> zbus::Result<()> {
        self.events.evicted_notifications(keys).await
    }

    pub(in crate::daemon) async fn publish_notifications_cleared(
        &self,
        keys: Vec<NotificationKey>,
    ) {
        if !keys.is_empty() {
            if let Err(error) = self.events.cleared_notifications(keys).await {
                warn!(
                    ?error,
                    "notification clear committed but close fanout failed"
                );
            }
        }
        // Empty clears also refresh clients whose materialized views are stale
        if let Err(error) = self.publish_snapshot_invalidated().await {
            warn!(
                ?error,
                "notification clear committed but snapshot invalidation failed"
            );
        }
        if let Err(error) = self.publish_state_changed().await {
            warn!(
                ?error,
                "notification clear committed but state fanout failed"
            );
        }
    }
}

impl DaemonEventPublisher {
    async fn notification_closed(
        &self,
        key: NotificationKey,
        reason: CloseReason,
        publish_freedesktop: bool,
    ) -> zbus::Result<()> {
        let mut first_error = None;
        if publish_freedesktop {
            match self.notification_context() {
                Ok(context) => {
                    if let Err(error) =
                        NotificationServer::notification_closed(&context, key.id, reason as u32)
                            .await
                    {
                        record_first_error(&mut first_error, error);
                    }
                }
                Err(error) => record_first_error(&mut first_error, error),
            }
        }
        match self.control_context() {
            Ok(context) => {
                if let Err(error) =
                    ControlServer::notification_closed(&context, key.id, key.generation, reason)
                        .await
                {
                    record_first_error(&mut first_error, error);
                }
            }
            Err(error) => record_first_error(&mut first_error, error),
        }
        first_error.map_or(Ok(()), Err)
    }

    async fn notification_change(
        &self,
        mode: NotificationSignalMode,
        key: NotificationKey,
        replaced: bool,
    ) -> zbus::Result<()> {
        match mode {
            NotificationSignalMode::Direct => {
                let context = self.control_context()?;
                if replaced {
                    ControlServer::notification_updated(&context, key.id, key.generation).await
                } else {
                    ControlServer::notification_added(&context, key.id, key.generation).await
                }
            }
            NotificationSignalMode::SnapshotOnly => self.snapshot_invalidated().await,
        }
    }

    async fn evicted_notifications(&self, keys: &[NotificationKey]) -> zbus::Result<()> {
        if keys.is_empty() {
            return Ok(());
        }
        let notification_context = self.notification_context()?;
        let control_context = self.control_context()?;
        let mut result = Ok(());
        for &key in keys {
            result = result.and(
                publish_both_closes(
                    &notification_context,
                    &control_context,
                    key,
                    CloseReason::Undefined,
                )
                .await,
            );
        }
        result
    }

    async fn cleared_notifications(&self, keys: Vec<NotificationKey>) -> zbus::Result<()> {
        let notification_context = self.notification_context()?;
        let control_context = self.control_context()?;

        // Drain every close even if an earlier send failed, with bounded concurrency
        let mut pending = stream::iter(keys)
            .map(|key| {
                publish_both_closes(
                    &notification_context,
                    &control_context,
                    key,
                    CloseReason::DismissedByUser,
                )
            })
            .buffer_unordered(CLEAR_ALL_CONCURRENCY);
        let mut result = Ok(());
        while let Some(sent) = pending.next().await {
            result = result.and(sent);
        }
        result
    }
}

async fn publish_both_closes(
    notification_context: &zbus::object_server::SignalEmitter<'_>,
    control_context: &zbus::object_server::SignalEmitter<'_>,
    key: NotificationKey,
    reason: CloseReason,
) -> zbus::Result<()> {
    let standard =
        NotificationServer::notification_closed(notification_context, key.id, reason as u32).await;
    // Control clients still need the generation when the standard signal fails
    let control =
        ControlServer::notification_closed(control_context, key.id, key.generation, reason).await;
    standard.and(control)
}
