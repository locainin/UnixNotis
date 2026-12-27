use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use super::super::worker::InstallLifecycle;
use crate::app::{App, ProgressState};
use crate::model::{ActionStep, StepStatus};

pub(super) fn app_with_steps() -> App {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);
    app.steps = vec![
        ActionStep {
            name: "first",
            status: StepStatus::Pending,
        },
        ActionStep {
            name: "second",
            status: StepStatus::Pending,
        },
    ];
    app.progress_state = ProgressState::Running;
    app
}

pub(super) fn recovery_context(
    paths: &crate::paths::InstallPaths,
) -> crate::actions::ActionContext<'_> {
    crate::test_support::action::test_context(paths, crate::model::ActionMode::Install)
}

pub(super) fn recovery_paths(root: &std::path::Path) -> crate::paths::InstallPaths {
    std::fs::create_dir_all(root).expect("create recovery fixture");
    crate::test_support::action::test_paths(root)
}

pub(super) fn guarded_lifecycle(alive: &Arc<AtomicBool>) -> InstallLifecycle {
    InstallLifecycle {
        activation: Some(crate::actions::DaemonActivationReservation::test_guard(
            Arc::clone(alive),
        )),
        release_pending: false,
    }
}
