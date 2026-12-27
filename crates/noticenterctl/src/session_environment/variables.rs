//! Session variables shared by service-manager backends

use std::env;
use std::ffi::OsString;

use anyhow::{bail, Result};
use unixnotis_core::service_manager::{
    validate_session_bus_address, SESSION_ENVIRONMENT_VARIABLES,
};

pub(super) fn validate_persisted_bus_address(address: Option<OsString>) -> Result<()> {
    let Some(address) = address else {
        return Ok(());
    };
    let address = address
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("session bus address is not valid UTF-8"))?;
    // Repair commands use the same stable-bus rule as fresh installations
    validate_session_bus_address(address, rustix::process::getuid().as_raw()).map_err(Into::into)
}

pub(super) fn present_import_variables() -> Result<Vec<&'static str>> {
    // Missing optional values stay in the manager instead of being cleared by a repair
    let present = SESSION_ENVIRONMENT_VARIABLES
        .iter()
        .copied()
        .filter(|name| env::var_os(name).is_some_and(|value| !value.is_empty()))
        .collect::<Vec<_>>();
    if present.is_empty() {
        bail!("no session environment variables found to import for the service manager");
    }
    // An empty argument list would make systemd import the complete process environment
    Ok(present)
}

pub(super) fn validate_session_environment(
    get_var: impl FnMut(&str) -> Option<OsString>,
) -> Result<()> {
    let missing = missing_session_variables(get_var);
    // Both values identify the compositor session and its private runtime root
    if !missing.is_empty() {
        bail!(
            "missing session variables: {}; run from the compositor session",
            missing.join(", ")
        );
    }
    Ok(())
}

pub(super) fn missing_session_variables(
    mut get_var: impl FnMut(&str) -> Option<OsString>,
) -> Vec<&'static str> {
    // Empty variables are equivalent to absent variables for process launches
    ["WAYLAND_DISPLAY", "XDG_RUNTIME_DIR"]
        .into_iter()
        .filter(|name| get_var(name).is_none_or(|value| value.is_empty()))
        .collect()
}
