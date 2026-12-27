use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;

use crate::actions::StepKind;
use crate::app::events::{UiMessage, WorkerEvent};
use crate::model::ActionMode;

use super::super::worker::{
    release_pending_after_completed_step, run_action_worker, run_install_step,
};
use super::support::guarded_lifecycle;

#[test]
fn empty_worker_plan_still_reports_completion() {
    let root = crate::test_support::fs::unique_temp_path("empty-worker-plan");
    let paths = crate::test_support::action::test_paths(&root);
    let (tx, rx) = mpsc::sync_channel(4);

    run_action_worker(&[], ActionMode::Install, &paths, None, None, &tx);

    assert!(matches!(
        rx.recv_timeout(std::time::Duration::from_secs(1))
            .expect("worker completion event"),
        UiMessage::Worker(WorkerEvent::Finished)
    ));
}

#[test]
fn service_install_keeps_activation_until_handoff() {
    let root = crate::test_support::fs::unique_temp_path("worker-guard");
    let paths = super::support::recovery_paths(&root);
    let mut ctx = super::support::recovery_context(&paths);
    let alive = Arc::new(AtomicBool::new(false));
    let mut lifecycle = guarded_lifecycle(&alive);

    run_install_step(StepKind::InstallService, &mut ctx, &mut lifecycle)
        .expect("write service artifacts under reservation");
    assert!(ctx.service_reload_required);
    lifecycle
        .prepare_handoff(|_| {
            assert!(alive.load(Ordering::Acquire));
            Ok(())
        })
        .expect("prepare controlled start");
    assert!(!alive.load(Ordering::Acquire));
    std::fs::remove_dir_all(root).expect("remove worker fixture");
}

#[test]
fn failed_service_preparation_keeps_activation_for_rollback() {
    let alive = Arc::new(AtomicBool::new(false));
    let mut lifecycle = guarded_lifecycle(&alive);

    lifecycle
        .prepare_handoff(|_| anyhow::bail!("refresh failed"))
        .expect_err("preparation failed");
    assert!(alive.load(Ordering::Acquire));
    assert!(lifecycle.activation.is_some());
}

#[test]
fn release_rollback_state_starts_at_binary_activation_and_ends_after_readiness() {
    assert!(release_pending_after_completed_step(
        false,
        StepKind::InstallBinaries
    ));
    assert!(!release_pending_after_completed_step(
        true,
        StepKind::EnableService
    ));
    assert!(release_pending_after_completed_step(
        true,
        StepKind::InstallService
    ));
    assert!(!release_pending_after_completed_step(
        false,
        StepKind::EnsureConfig
    ));
}

#[test]
fn failed_step_finishes_without_starting_the_next_step() {
    let root = crate::test_support::fs::unique_temp_path("worker-failed-step");
    let paths = super::support::recovery_paths(&root);
    let (tx, rx) = mpsc::sync_channel(16);

    // Both steps require the reservation obtained by StopDaemon
    run_action_worker(
        &[StepKind::InstallBinaries, StepKind::InstallService],
        ActionMode::Install,
        &paths,
        None,
        None,
        &tx,
    );

    let events = rx.try_iter().collect::<Vec<_>>();
    assert!(matches!(events.as_slice(), [
        UiMessage::Worker(WorkerEvent::StepStarted(0)),
        UiMessage::Worker(WorkerEvent::StepFailed { index: 0, summary, .. }),
        UiMessage::Worker(WorkerEvent::Finished)
    ] if summary.contains("binary installation requires daemon activation reservation")));
    std::fs::remove_dir_all(root).expect("remove worker fixture");
}
