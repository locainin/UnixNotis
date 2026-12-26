use std::fs;
use std::path::Path;

use super::super::super::backends::sync_systemd;
use crate::system_tools::routing::use_fake_tool_bin;
use crate::test_support::TempDirGuard;
use crate::test_support::{test_env_lock, EnvGuard};

#[test]
fn systemd_sync_imports_present_allowlisted_values_and_restarts() {
    let _environment = test_env_lock();
    let tools = TempDirGuard::new("systemd-sync");
    let log = tools.path().join("commands.log");
    write_logging_tools(&tools, &log);
    let _wayland = EnvGuard::set("WAYLAND_DISPLAY", "wayland-1");
    let _display = EnvGuard::set("DISPLAY", ":1");
    let _runtime = EnvGuard::set("XDG_RUNTIME_DIR", "/run/user/1000");
    let _desktop = EnvGuard::set("XDG_CURRENT_DESKTOP", "Hyprland");
    let _session_type = EnvGuard::set("XDG_SESSION_TYPE", "wayland");
    let _session_desktop = EnvGuard::set("XDG_SESSION_DESKTOP", "Hyprland");
    let _bus = EnvGuard::set("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1000/bus");
    let _unrelated = EnvGuard::set("UNIXNOTIS_TEST_UNRELATED", "keep");
    let _tools = use_fake_tool_bin(tools.path());

    sync_systemd().expect("synchronize systemd environment");

    let calls = fs::read_to_string(log).expect("read systemd command log");
    assert!(calls.contains("--user import-environment"));
    assert!(calls.contains("--user --no-block restart unixnotis-daemon.service"));
    let import = calls
        .lines()
        .find(|line| line.contains("import-environment"))
        .expect("systemd import command");
    assert!(import.contains("DBUS_SESSION_BUS_ADDRESS"));
    assert!(!import.contains(" PATH"));
    assert!(!import.contains("UNIXNOTIS_TEST_UNRELATED"));
}

#[test]
fn systemd_sync_keeps_manager_state_when_calling_bus_address_is_missing() {
    let _environment = test_env_lock();
    let tools = TempDirGuard::new("systemd-sync-preserves-bus");
    let log = tools.path().join("commands.log");
    write_logging_tools(&tools, &log);
    let _wayland = EnvGuard::set("WAYLAND_DISPLAY", "wayland-1");
    let _runtime = EnvGuard::set("XDG_RUNTIME_DIR", "/run/user/1000");
    let _display = EnvGuard::remove("DISPLAY");
    let _desktop = EnvGuard::remove("XDG_CURRENT_DESKTOP");
    let _session_type = EnvGuard::remove("XDG_SESSION_TYPE");
    let _session_desktop = EnvGuard::remove("XDG_SESSION_DESKTOP");
    let _bus = EnvGuard::remove("DBUS_SESSION_BUS_ADDRESS");
    let _tools = use_fake_tool_bin(tools.path());

    sync_systemd().expect("synchronize systemd environment");

    let calls = fs::read_to_string(log).expect("read systemd command log");
    assert!(!calls.contains("unset-environment"));
    assert!(calls.contains("--user --no-block restart unixnotis-daemon.service"));
    let import = calls
        .lines()
        .find(|line| line.contains("--user import-environment"))
        .expect("systemd import command");
    assert!(import.contains("WAYLAND_DISPLAY"));
    assert!(import.contains("XDG_RUNTIME_DIR"));
    assert!(!import.contains("DBUS_SESSION_BUS_ADDRESS"));
    assert!(!import.contains("FOREIGN_SESSION_VALUE"));
}

#[test]
fn systemd_sync_rejects_empty_import_set_without_running_manager_commands() {
    let _environment = test_env_lock();
    let tools = TempDirGuard::new("systemd-sync-empty");
    let log = tools.path().join("commands.log");
    write_logging_tools(&tools, &log);
    let _wayland = EnvGuard::remove("WAYLAND_DISPLAY");
    let _display = EnvGuard::remove("DISPLAY");
    let _runtime = EnvGuard::remove("XDG_RUNTIME_DIR");
    let _desktop = EnvGuard::remove("XDG_CURRENT_DESKTOP");
    let _session_type = EnvGuard::remove("XDG_SESSION_TYPE");
    let _session_desktop = EnvGuard::remove("XDG_SESSION_DESKTOP");
    let _bus = EnvGuard::remove("DBUS_SESSION_BUS_ADDRESS");
    let _tools = use_fake_tool_bin(tools.path());

    let error = sync_systemd().expect_err("empty import set must be rejected");

    assert!(error
        .to_string()
        .contains("no session environment variables"));
    assert!(!log.exists());
}

#[test]
fn systemd_sync_rejects_invalid_bus_before_running_manager_commands() {
    let _environment = test_env_lock();
    let tools = TempDirGuard::new("systemd-sync-invalid-bus");
    let log = tools.path().join("commands.log");
    write_logging_tools(&tools, &log);
    let _wayland = EnvGuard::set("WAYLAND_DISPLAY", "wayland-1");
    let _runtime = EnvGuard::set("XDG_RUNTIME_DIR", "/run/user/1000");
    let _bus = EnvGuard::set("DBUS_SESSION_BUS_ADDRESS", "unix:path=/tmp/transient");
    let _config = EnvGuard::set("XDG_CONFIG_HOME", tools.path());
    let _tools = use_fake_tool_bin(tools.path());

    let error =
        crate::session_environment::sync::sync(crate::cli::DoctorServiceManagerArg::Systemd)
            .expect_err("invalid bus address must be rejected before mutation");

    assert!(error
        .to_string()
        .contains("nonstandard session bus address"));
    assert!(!log.exists());
}

#[test]
fn systemd_sync_stops_before_restart_when_activation_import_fails() {
    assert_systemd_sync_stops_before_restart("dbus-update-activation-environment");
}

#[test]
fn systemd_sync_stops_before_restart_when_manager_import_fails() {
    assert_systemd_sync_stops_before_restart("systemctl");
}

fn assert_systemd_sync_stops_before_restart(failing_tool: &str) {
    let _environment = test_env_lock();
    let tools = TempDirGuard::new("systemd-sync-import-failure");
    let log = tools.path().join("commands.log");
    write_status_tools(&tools, &log, failing_tool);
    let _wayland = EnvGuard::set("WAYLAND_DISPLAY", "wayland-1");
    let _runtime = EnvGuard::set("XDG_RUNTIME_DIR", "/run/user/1000");
    let _tools = use_fake_tool_bin(tools.path());

    let error = sync_systemd().expect_err("activation import failure must stop sync");

    assert!(error.to_string().contains("status"));
    let calls = fs::read_to_string(log).expect("read systemd command log");
    if failing_tool == "systemctl" {
        assert!(calls.contains("--user import-environment"));
    } else {
        assert!(!calls.contains("--user"));
    }
    assert!(!calls.contains("restart"));
}

fn write_logging_tools(tools: &TempDirGuard, log: &Path) {
    write_status_tools(tools, log, "");
}

fn write_status_tools(tools: &TempDirGuard, log: &Path, failing_tool: &str) {
    // A single fake manager fixture keeps command assertions consistent across cases
    for name in ["dbus-update-activation-environment", "systemctl"] {
        let status = i32::from(name == failing_tool) * 17;
        tools.write_executable(
            name,
            &format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nexit {status}\n",
                log.display(),
            ),
        );
    }
}
