use std::collections::{HashMap, HashSet, VecDeque};

use tracing::debug;
use unixnotis_core::{popup_allowed_by_state, ControlState, NotificationView, PopupDeliveryStage};

use super::super::entry::PopupEntry;
use super::super::UiState;

struct ReconcilePlan {
    // Local rows missing from the daemon snapshot
    stale_ids: Vec<u32>,
    // Rows that must be inserted or updated to match daemon truth
    updates: Vec<NotificationView>,
    // Final order copied from the daemon seed
    desired_order: VecDeque<u32>,
}

impl UiState {
    pub(in super::super) fn reconcile_seed(&mut self, active: Vec<NotificationView>) {
        // Refresh source indexes before deciding which materialized rows need rebuilding
        self.refresh_icon_sources_if_needed();
        // Seed is a full snapshot, so desired popups come only from this list
        let desired = desired_seed_popups(active, &self.control_state)
            .into_iter()
            .filter(|notification| !self.hidden_popups.contains(&notification.key()))
            .collect::<Vec<_>>();
        let plan = build_reconcile_plan(
            &mut self.popups,
            &self.popup_order,
            desired,
            self.icon_source_generation,
        );

        // Remove old ids first so inserts and updates work on the final set
        for id in plan.stale_ids {
            self.remove_popup_entry(id);
        }

        // Walk oldest to newest so front insertion lands in daemon order
        let mut force_region_refresh = false;
        for notification in plan.updates.into_iter().rev() {
            force_region_refresh |= self.update_popup_internal(notification, true, false);
        }

        // Seed order wins even if local insert timing was different before reconnect
        self.popup_order = plan.desired_order;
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

fn build_reconcile_plan(
    local: &mut HashMap<u32, PopupEntry>,
    local_order: &VecDeque<u32>,
    mut desired: Vec<NotificationView>,
    icon_source_generation: u64,
) -> ReconcilePlan {
    let desired_order = desired
        .iter()
        .map(|notification| notification.id)
        .collect::<VecDeque<_>>();
    let desired_ids = desired_order.iter().copied().collect::<HashSet<_>>();
    let stale_ids = local_order
        .iter()
        .copied()
        .filter(|id| !desired_ids.contains(id))
        .collect();

    // Keep the seed's owned payloads so updates never copy image buffers
    desired.retain(|notification| {
        let Some(entry) = local.get_mut(&notification.id) else {
            return true;
        };
        // Queued rows will use current icons when first built
        if !entry.is_materialized() {
            entry.icon_source_generation = icon_source_generation;
        }
        entry.icon_source_generation != icon_source_generation
            || entry.notification != *notification
    });

    ReconcilePlan {
        // Plan keeps remove, update, and order work in one place
        stale_ids,
        updates: desired,
        desired_order,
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
