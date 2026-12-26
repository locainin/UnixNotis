use std::collections::{HashSet, VecDeque};

use tracing::debug;
use unixnotis_core::{
    popup_allowed_by_state, ControlState, NotificationKey, NotificationView, PopupDeliveryStage,
};

use super::super::UiState;

impl UiState {
    pub(in super::super) fn reconcile_seed(
        &mut self,
        candidates: Vec<NotificationView>,
        active_order: Option<Vec<NotificationKey>>,
    ) {
        self.refresh_icon_sources_if_needed();
        let mut desired = desired_seed_popups(candidates, &self.control_state);
        desired.retain(|row| !self.popup_was_hidden(row.key()));
        let order = match active_order {
            // A fresh owner may only create rows from its candidate list
            None => desired.iter().map(|row| row.id).collect::<VecDeque<_>>(),
            Some(active) => {
                // ListActive supplies order and confirms existing cards, never admission
                let eligible = desired
                    .iter()
                    .map(NotificationView::key)
                    .collect::<HashSet<_>>();
                active
                    .into_iter()
                    .filter(|key| {
                        eligible.contains(key)
                            || self.popups.get(&key.id).is_some_and(|entry| {
                                entry.is_materialized()
                                    && entry.notification.key() == *key
                                    && popup_allowed_by_state(
                                        entry.notification.urgency,
                                        &self.control_state,
                                    )
                            })
                    })
                    .map(|key| key.id)
                    .collect()
            }
        };

        let wanted = order.iter().copied().collect::<HashSet<_>>();
        for id in std::mem::take(&mut self.popup_order) {
            if !wanted.contains(&id) {
                self.remove_popup_entry(id);
            }
        }

        // Let mutation compare the payload once, including potentially large image buffers
        let mut force_region_refresh = false;
        for notification in desired {
            force_region_refresh |= self.update_popup_internal(notification, true, false);
        }
        self.popup_order = order;
        self.update_popup_visibility(force_region_refresh);
        debug!(total = self.popup_order.len(), "popup seed reconciled");
    }

    pub(in super::super) fn retain_allowed_popups(&mut self) {
        // State changes only remove popups that are no longer allowed
        let remove_ids: Vec<u32> = self
            .popups
            .iter()
            .filter_map(|(id, entry)| {
                (!popup_allowed_by_state(entry.notification.urgency, &self.control_state))
                    .then_some(*id)
            })
            .collect();
        let removed_any = !remove_ids.is_empty();
        for id in remove_ids {
            self.remove_popup_entry(id);
        }
        if removed_any {
            // Filter once even if a gate change suppresses the entire backlog
            self.popup_order.retain(|id| self.popups.contains_key(id));
            self.update_popup_visibility(false);
        }
    }
}

pub(super) fn desired_seed_popups(
    active: Vec<NotificationView>,
    state: &ControlState,
) -> Vec<NotificationView> {
    // Seed filtering uses the same gate as runtime state changes
    // This keeps reconnect snapshots and live signals on the same visibility rules
    active
        .into_iter()
        .filter(|notification| {
            popup_allowed_by_state(notification.urgency, state)
                && notification.popup_decision.delivery_stage.rank()
                    < PopupDeliveryStage::Visible.rank()
        })
        .collect()
}

#[cfg(test)]
#[path = "tests/reconcile.rs"]
mod tests;
