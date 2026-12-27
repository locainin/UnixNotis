use std::ffi::OsString;

use super::super::variables::{
    missing_session_variables, present_import_variables, validate_persisted_bus_address,
    validate_session_environment,
};
use crate::test_support::{test_env_lock, EnvGuard};
use unixnotis_core::service_manager::SESSION_ENVIRONMENT_VARIABLES;

#[test]
fn session_environment_reports_empty_required_values_as_missing() {
    let missing = missing_session_variables(|name| match name {
        "WAYLAND_DISPLAY" => Some(OsString::from("wayland-1")),
        "XDG_RUNTIME_DIR" => Some(OsString::new()),
        _ => None,
    });

    assert_eq!(missing, vec!["XDG_RUNTIME_DIR"]);
}

#[test]
fn session_environment_reports_every_absent_required_value() {
    let missing = missing_session_variables(|_| None);

    assert_eq!(missing, vec!["WAYLAND_DISPLAY", "XDG_RUNTIME_DIR"]);
}

#[test]
fn complete_session_environment_passes_validation() {
    let missing = missing_session_variables(|_| Some(OsString::from("present")));

    assert!(missing.is_empty());
    validate_session_environment(|_| Some(OsString::from("present")))
        .expect("complete session environment");
}

#[test]
fn missing_session_environment_returns_an_actionable_error() {
    let error = validate_session_environment(|_| None)
        .expect_err("missing session values must be rejected");

    assert!(error.to_string().contains("WAYLAND_DISPLAY"));
    assert!(error.to_string().contains("XDG_RUNTIME_DIR"));
}

#[test]
fn repair_environment_allowlist_includes_bus_but_excludes_shell_path() {
    assert!(SESSION_ENVIRONMENT_VARIABLES.contains(&"DBUS_SESSION_BUS_ADDRESS"));
    assert!(!SESSION_ENVIRONMENT_VARIABLES.contains(&"PATH"));
}

#[test]
fn present_import_variables_omits_missing_and_empty_values() {
    let _environment = test_env_lock();
    let _wayland = EnvGuard::set("WAYLAND_DISPLAY", "wayland-1");
    let _runtime = EnvGuard::set("XDG_RUNTIME_DIR", "/run/user/1000");
    let _display = EnvGuard::set("DISPLAY", "");
    let _desktop = EnvGuard::remove("XDG_CURRENT_DESKTOP");
    let _session_type = EnvGuard::remove("XDG_SESSION_TYPE");
    let _session_desktop = EnvGuard::remove("XDG_SESSION_DESKTOP");
    let _bus = EnvGuard::remove("DBUS_SESSION_BUS_ADDRESS");

    let variables = present_import_variables().expect("required values are present");

    assert_eq!(variables, vec!["WAYLAND_DISPLAY", "XDG_RUNTIME_DIR"]);
}

#[test]
fn stable_calling_shell_bus_address_passes_repair_validation() {
    let address = format!(
        "unix:path=/run/user/{}/bus",
        rustix::process::getuid().as_raw()
    );
    validate_persisted_bus_address(Some(OsString::from(address)))
        .expect("systemd should accept the stable bus address");
}

#[test]
fn transient_calling_shell_bus_address_is_rejected() {
    let error = validate_persisted_bus_address(Some(OsString::from("unix:path=/tmp/transient")))
        .expect_err("transient bus must be rejected");

    assert!(error
        .to_string()
        .contains("nonstandard session bus address"));
}
