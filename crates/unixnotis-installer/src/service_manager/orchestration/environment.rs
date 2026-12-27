//! Session startup and environment propagation dispatch

use super::super::backends::{dinit, runit, s6, systemd};
use super::super::contract::{CommandSpec, ServiceArtifact};
use super::model::{ServiceManager, ServiceManagerKind};

impl ServiceManager {
    pub fn hyprland_startup_commands(&self) -> Vec<String> {
        // One repair process validates the session, imports its allowlisted variables, and
        // restarts the selected service in order, so Hyprland cannot race those steps
        vec![format!(
            "noticenterctl doctor repair-session --service-manager {}",
            self.kind.repair_session_argument()
        )]
    }

    pub fn environment_sync_commands(
        &self,
        import_vars: &[(&str, String)],
        dbus_update_available: bool,
    ) -> Vec<CommandSpec> {
        // Command-backed managers use argv while artifact-backed managers return no command
        match self.kind {
            ServiceManagerKind::Systemd => {
                systemd::environment_sync_commands(import_vars, dbus_update_available)
            }
            ServiceManagerKind::Dinit => dinit::environment_sync_commands(import_vars),
            ServiceManagerKind::Runit => runit::environment_sync_commands(),
            ServiceManagerKind::S6 => s6::environment_sync_commands(),
        }
    }

    pub fn environment_sync_artifacts(
        &self,
        import_var_names: &[&str],
        import_vars: &[(&str, String)],
    ) -> Vec<ServiceArtifact> {
        // Runit and s6 need envdir artifacts because their control tools do not import environment
        match self.kind {
            ServiceManagerKind::Systemd | ServiceManagerKind::Dinit => Vec::new(),
            ServiceManagerKind::Runit => runit::environment_sync_artifacts(
                &self.artifact_root,
                import_var_names,
                import_vars,
            ),
            ServiceManagerKind::S6 => {
                s6::environment_sync_artifacts(&self.artifact_root, import_var_names, import_vars)
            }
        }
    }

    pub const fn uses_dbus_environment_helper(&self) -> bool {
        // Other managers use native import commands or envdir artifacts
        matches!(self.kind, ServiceManagerKind::Systemd)
    }
}
