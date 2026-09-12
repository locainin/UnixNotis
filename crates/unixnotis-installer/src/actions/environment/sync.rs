//! Session environment import for D-Bus activation and the selected service manager

use std::env;

use anyhow::{anyhow, Result};

use unixnotis_core::program_in_path;
use unixnotis_core::service_manager::{
    validate_session_bus_address, SESSION_ENVIRONMENT_VARIABLES,
};

use super::super::{
    install::write_service_artifact, log_line, run_command_without_stdout, ActionContext,
};

const HYPR_REQUIRED_VARS: [&str; 2] = ["WAYLAND_DISPLAY", "XDG_RUNTIME_DIR"];

pub fn sync_user_environment(ctx: &mut ActionContext) -> Result<()> {
    // This step only updates manager environment
    // Service start or restart stays owned by the caller
    // Require the minimum Wayland session state before import is attempted
    // Without these two values, a started daemon cannot find the compositor or runtime bus
    let missing_required = HYPR_REQUIRED_VARS
        .iter()
        .copied()
        .filter(|var| env::var_os(var).is_none_or(|value| value.is_empty()))
        .collect::<Vec<_>>();
    if !missing_required.is_empty() {
        let message = format!(
            "missing session variables: {}; run from a Wayland session",
            missing_required.join(", ")
        );
        log_line(ctx, format!("Error: {message}"));
        return Err(anyhow!(message));
    }

    // Track whether the daemon's actual manager environment was updated
    let mut manager_updated = false;
    let dbus_update_available = program_in_path("dbus-update-activation-environment");
    if !dbus_update_available {
        log_line(
            ctx,
            "Warning: dbus-update-activation-environment not found; session env may be stale",
        );
    }

    // Validate the bus before writing any service artifact or invoking a manager
    let import_var_names = SESSION_ENVIRONMENT_VARIABLES;
    validate_persisted_bus_address()?;
    // Import only known non-empty session variables that are present in this process
    // Missing optional values stay untouched so nested and unusual sessions keep working
    let mut vars = Vec::new();
    for &var in import_var_names {
        let Some(value) = env::var_os(var).filter(|value| !value.is_empty()) else {
            continue;
        };
        let value = value
            .into_string()
            .map_err(|_value| anyhow!("session variable {var} is not valid UTF-8"))?;
        vars.push((var, value));
    }
    let env_artifacts = ctx
        .paths
        .service
        .environment_sync_artifacts(import_var_names, &vars);
    for artifact in &env_artifacts {
        // Artifact-based managers persist a small envdir instead of importing into a daemon
        write_service_artifact(ctx, artifact)?;
        manager_updated = true;
    }
    if !env_artifacts.is_empty() {
        log_line(ctx, "Environment synced with service environment files");
    }

    let specs = ctx
        .paths
        .service
        .environment_sync_commands(&vars, dbus_update_available);
    for spec in specs {
        log_line(ctx, format!("Syncing environment with {}", spec.program()));
        // The activation helper is best effort; systemd's own import is the required path
        let optional_activation_helper = spec.program() == "dbus-update-activation-environment";
        // Import commands can echo names or values on stdout on some setups
        let command = match spec.to_command() {
            Ok(command) => command,
            Err(err) => {
                log_line(ctx, format!("Warning: {err}"));
                continue;
            }
        };
        if let Err(err) = run_command_without_stdout(ctx, spec.label(), command, None) {
            log_line(ctx, format!("Warning: {err}"));
            continue;
        }
        log_line(ctx, format!("Environment synced with {}", spec.program()));
        if !optional_activation_helper {
            manager_updated = true;
        }
    }

    if !manager_updated {
        // At least one manager must accept the import or the next service start can inherit stale env
        let message = "failed to synchronize service manager environment";
        log_line(ctx, format!("Error: {message}"));
        return Err(anyhow!(message));
    }

    // Service start or restart stays owned by the caller so install avoids double boot
    Ok(())
}

fn validate_persisted_bus_address() -> Result<()> {
    let Some(address) = env::var_os("DBUS_SESSION_BUS_ADDRESS") else {
        return Ok(());
    };
    let address = address
        .to_str()
        .ok_or_else(|| anyhow!("session bus address is not valid UTF-8"))?;
    // Every manager may publish only the stable runtime bus for this uid
    validate_session_bus_address(address, rustix::process::getuid().as_raw()).map_err(Into::into)
}
