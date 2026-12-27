//! Worker execution and guarded installation lifecycle

use anyhow::{Context, Result};
use std::sync::mpsc;

use crate::actions::{
    commit_pending_release, ensure_selected_service_inactive, run_step_with_reservation,
    start_service_and_verify, stop_active_daemon, ActionContext, DaemonActivationReservation,
    StepKind,
};
use crate::app::events::{UiMessage, WorkerEvent};
use crate::app::workflow::recovery::{
    hold_activation_inhibition, recover_install_failure, InstallFailureRecovery,
};
use crate::model::ActionMode;
use crate::paths::InstallPaths;

pub const fn action_requires_install_state(mode: ActionMode) -> bool {
    matches!(mode, ActionMode::Install)
}

pub struct InstallLifecycle {
    // This guard lives across StopDaemon, binary publication, and service preparation
    pub(super) activation: Option<DaemonActivationReservation>,
    // A committed binary step leaves a reversible pending generation behind
    pub(super) release_pending: bool,
}

impl InstallLifecycle {
    pub(super) fn prepare_handoff(
        &mut self,
        prepare: impl FnOnce(&DaemonActivationReservation) -> Result<()>,
    ) -> Result<()> {
        let reservation = self
            .activation
            .as_ref()
            .context("service start requires daemon activation reservation")?;
        // A failed refresh must leave the guard available for rollback
        prepare(reservation)?;
        self.activation = None;
        Ok(())
    }

    pub(super) const fn new() -> Self {
        Self {
            activation: None,
            release_pending: false,
        }
    }
}

pub fn run_action_worker(
    plan: &[StepKind],
    mode: ActionMode,
    paths: &InstallPaths,
    install_state: Option<crate::actions::InstallState>,
    restore_backup: Option<std::path::PathBuf>,
    ui_tx: &mpsc::SyncSender<UiMessage>,
) {
    // One worker runs the entire plan, including any rollback after a failed step
    let mut ctx = ActionContext {
        paths,
        install_state,
        log_tx: ui_tx.clone(),
        action_mode: mode,
        restore_backup,
        // Refresh by default until artifact installation proves the files are unchanged
        service_reload_required: true,
    };
    let mut lifecycle = InstallLifecycle::new();
    for (index, step) in plan.iter().enumerate() {
        // Index maps to app.steps in the UI state
        let _ = ui_tx.send(UiMessage::Worker(WorkerEvent::StepStarted(index)));

        let result = if mode == ActionMode::Install {
            run_install_step(*step, &mut ctx, &mut lifecycle)
        } else {
            run_step_with_reservation(*step, &mut ctx, None)
        };

        match result {
            Ok(()) => {
                lifecycle.release_pending =
                    release_pending_after_completed_step(lifecycle.release_pending, *step);
                // Successful steps advance the progress list in order
                let _ = ui_tx.send(UiMessage::Worker(WorkerEvent::StepCompleted(index)));
            }
            Err(err) => {
                let recovery = recover_install_failure(&mut ctx, &mut lifecycle, err);
                let _ = ui_tx.send(UiMessage::Worker(recovery.event(index)));
                if matches!(recovery, InstallFailureRecovery::ActivationInhibited(_)) {
                    // Keep the worker and its installer lock alive until manual recovery
                    hold_activation_inhibition(lifecycle);
                }
                // Never run later steps after a failure
                break;
            }
        }
    }

    let _ = ui_tx.send(UiMessage::Worker(WorkerEvent::Finished));
}

pub(super) fn run_install_step(
    step: StepKind,
    ctx: &mut ActionContext,
    lifecycle: &mut InstallLifecycle,
) -> Result<()> {
    match step {
        StepKind::StopDaemon => {
            stop_active_daemon(ctx)?;
            let reservation = DaemonActivationReservation::acquire()
                .context("reserve daemon activation after shutdown")?;
            ensure_selected_service_inactive(ctx.paths)
                .context("recheck selected service after activation reservation")?;
            lifecycle.activation = Some(reservation);
            Ok(())
        }
        StepKind::EnableService => {
            lifecycle.prepare_handoff(|reservation| {
                crate::actions::prepare_service_start_under_reservation(ctx, reservation)?;
                ensure_selected_service_inactive(ctx.paths)
                    .context("verify service remains inactive after artifact refresh")
            })?;
            start_service_and_verify(ctx, crate::actions::enforce_service_readiness)?;
            commit_pending_release(ctx.paths).context("commit ready binary release generation")?;
            Ok(())
        }
        _ => run_step_with_reservation(step, ctx, lifecycle.activation.as_ref()),
    }
}

pub(super) const fn release_pending_after_completed_step(current: bool, step: StepKind) -> bool {
    match step {
        // Binary activation stays reversible until the matching service passes readiness
        StepKind::InstallBinaries => true,
        StepKind::EnableService => false,
        _ => current,
    }
}
