//! Popup state seeding and live refresh for one control owner

use std::collections::HashMap;

use anyhow::{Context, Result};
use unixnotis_core::{
    timed_dbus_call, ControlProxy, ControlState, NotificationKey, NotificationView,
    PopupAdmissionView, PopupDeliveryStage,
};

use super::types::UiEvent;

#[derive(Clone, Copy)]
pub(super) enum SeedKind {
    Initial,
    Refresh,
}

pub(super) trait PopupSeedSource {
    async fn state(&self) -> zbus::Result<ControlState>;
    async fn candidates(&self) -> zbus::Result<Vec<NotificationView>>;
    async fn active(&self) -> zbus::Result<Vec<NotificationView>>;
}

impl PopupSeedSource for ControlProxy<'_> {
    async fn state(&self) -> zbus::Result<ControlState> {
        timed_dbus_call(self.get_state()).await
    }

    async fn candidates(&self) -> zbus::Result<Vec<NotificationView>> {
        timed_dbus_call(self.list_popup_candidates()).await
    }

    async fn active(&self) -> zbus::Result<Vec<NotificationView>> {
        timed_dbus_call(self.list_active()).await
    }
}

pub(super) async fn seed_state(
    source: &impl PopupSeedSource,
    sender: &async_channel::Sender<UiEvent>,
    kind: SeedKind,
) -> Result<()> {
    let state = source.state().await.context("GetState")?;
    let candidates = source.candidates().await.context("ListPopupCandidates")?;
    let (candidates, active_order) = match kind {
        // Reconnects never replay cards that another renderer already showed
        SeedKind::Initial => (candidates, None),
        SeedKind::Refresh => {
            // Release candidate image buffers before reading the latest active snapshot
            let remaining = candidates
                .into_iter()
                .map(|row| (row.key(), row.popup_hide_after_ms))
                .collect();
            let active = source.active().await.context("ListActive")?;
            let (rows, order) = refresh_rows(remaining, active);
            (rows, Some(order))
        }
    };
    sender
        .send(UiEvent::Seed {
            state,
            candidates,
            active_order,
        })
        .await
        .context("UI delivery failed because the popup queue closed")
}

fn refresh_rows(
    mut remaining: HashMap<NotificationKey, u64>,
    active: Vec<NotificationView>,
) -> (Vec<NotificationView>, Vec<NotificationKey>) {
    let mut candidates = Vec::new();
    let mut order = Vec::new();
    for mut row in active {
        if !matches!(
            row.popup_decision.admission_at_commit,
            PopupAdmissionView::Show | PopupAdmissionView::RendererUnavailable
        ) {
            continue;
        }
        // Only the later read may confirm that an earlier candidate is still active
        let key = row.key();
        order.push(key);
        if row.popup_decision.delivery_stage == PopupDeliveryStage::Visible {
            continue;
        }
        if let Some(timeout) = remaining.remove(&key) {
            // ListActive carries the original duration while candidates carry time left
            row.popup_hide_after_ms = timeout;
            candidates.push(row);
        }
    }
    (candidates, order)
}

#[cfg(test)]
#[path = "tests/seed.rs"]
mod tests;
