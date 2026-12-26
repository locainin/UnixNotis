//! Worker fixtures for installer actions

use std::sync::mpsc;

use crate::actions::ActionContext;
use crate::app::events::UiMessage;
use crate::model::ActionMode;
use crate::paths::InstallPaths;
use crate::service_manager::ServiceManager;

pub fn test_paths(root: &std::path::Path) -> InstallPaths {
    let home = root.join("home");
    InstallPaths {
        repo_root: root.to_path_buf(),
        bin_dir: home.join(".local/bin"),
        service: ServiceManager::systemd_user(home.join(".config/systemd/user")),
    }
}

pub fn test_context(paths: &InstallPaths, mode: ActionMode) -> ActionContext<'_> {
    // Disconnect the receiver so tests that ignore logs never block a bounded sender
    context_with_logs(paths, mode).0
}

pub fn context_with_logs(
    paths: &InstallPaths,
    action_mode: ActionMode,
) -> (ActionContext<'_>, mpsc::Receiver<UiMessage>) {
    let (log_tx, logs) = mpsc::sync_channel(64);
    let context = ActionContext {
        paths,
        action_mode,
        log_tx,
        install_state: None,
        restore_backup: None,
        service_reload_required: false,
    };
    (context, logs)
}
