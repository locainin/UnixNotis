use std::path::PathBuf;

use crate::service_manager::{ServiceArtifactKind, ServiceArtifactRefresh, ServiceManager};

use super::super::systemd::{CONTROL_ACTIVATION_SERVICE, SERVICE_NAME as UNIXNOTIS_DAEMON_SERVICE};

#[test]
fn systemd_backend_renders_exact_unit_artifact() {
    let manager = ServiceManager::systemd_user(PathBuf::from("/tmp/systemd/user"));
    let artifacts = manager.artifacts(std::path::Path::new("/tmp/bin"));

    assert_eq!(artifacts.len(), 2);
    assert_eq!(
        artifacts[0].path,
        PathBuf::from("/tmp/systemd/user").join(UNIXNOTIS_DAEMON_SERVICE)
    );
    assert_eq!(artifacts[0].kind, ServiceArtifactKind::File);
    assert_eq!(
        artifacts[0]
            .contents
            .as_ref()
            .expect("systemd artifact should render contents"),
        "[Unit]\n\
         Description=UnixNotis Notification Daemon\n\
         After=graphical-session.target\n\
         PartOf=graphical-session.target\n\
         \n\
         [Service]\n\
         Type=dbus\n\
         BusName=com.unixnotis.Control\n\
         ExecStart=/tmp/bin/unixnotis-daemon\n\
         Restart=on-failure\n\
         RestartSec=1\n\
         TimeoutStartSec=20\n\
         TimeoutStopSec=10\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n"
    );
    assert_eq!(
        artifacts[1].path,
        PathBuf::from("/tmp")
            .join("share")
            .join("dbus-1")
            .join("services")
            .join(CONTROL_ACTIVATION_SERVICE)
    );
    assert_eq!(artifacts[1].kind, ServiceArtifactKind::File);
    assert_eq!(
        artifacts[1]
            .contents
            .as_ref()
            .expect("activation artifact should render contents"),
        "[D-BUS Service]\n\
         Name=com.unixnotis.Control\n\
         Exec=/tmp/bin/unixnotis-daemon\n\
         SystemdService=unixnotis-daemon.service\n"
    );
}

#[test]
fn systemd_backend_commands_match_existing_behavior() {
    let manager = ServiceManager::systemd_user(PathBuf::from("/tmp/systemd/user"));

    // Enabled state uses the native status check while active state uses explicit properties
    let enabled = manager
        .is_enabled_command()
        .expect("systemd has an enabled-state command");
    assert_eq!(
        enabled.args(),
        &["--user", "is-enabled", "--quiet", UNIXNOTIS_DAEMON_SERVICE]
    );

    let active = manager.active_probe();
    assert_eq!(
        active.command().args(),
        &[
            "--user",
            "show",
            "--property=LoadState",
            "--property=ActiveState",
            UNIXNOTIS_DAEMON_SERVICE
        ]
    );
    assert_eq!(
        active.parser_state(true, "LoadState=loaded\nActiveState=inactive\n"),
        crate::service_manager::contract::ServiceProbeState::Inactive
    );
    assert_eq!(
        active.parser_state(true, "LoadState=not-found\nActiveState=inactive\n"),
        crate::service_manager::contract::ServiceProbeState::Absent
    );
    assert_eq!(
        active.parser_state(false, "Failed to connect to bus\n"),
        crate::service_manager::contract::ServiceProbeState::Indeterminate
    );

    // Unit file changes still require daemon-reload before enable/start
    let Some(ServiceArtifactRefresh::Command(reload)) = manager.refresh_after_artifact_change()
    else {
        panic!("systemd should refresh through daemon-reload");
    };
    assert_eq!(reload.args(), &["--user", "daemon-reload"]);

    let enable = manager.enable_now_command();
    assert_eq!(
        enable.args(),
        &["--user", "enable", "--now", UNIXNOTIS_DAEMON_SERVICE]
    );

    let prepare = manager
        .prepare_start_command()
        .expect("systemd should clear temporary masks before starting");
    assert_eq!(
        prepare.args(),
        &["--user", "--runtime", "unmask", UNIXNOTIS_DAEMON_SERVICE]
    );

    let start = manager.start_command();
    assert_eq!(start.args(), &["--user", "start", UNIXNOTIS_DAEMON_SERVICE]);

    let disable = manager.disable_now_command();
    assert_eq!(
        disable.args(),
        &["--user", "disable", "--now", UNIXNOTIS_DAEMON_SERVICE]
    );

    // Reinstall should stop only UnixNotis and never broaden into user-session targets
    let stop = manager.stop_for_reinstall_command();
    assert_eq!(stop.args(), &["--user", "stop", UNIXNOTIS_DAEMON_SERVICE]);
}

#[test]
fn hyprland_startup_uses_serialized_session_repair() {
    let manager = ServiceManager::systemd_user(PathBuf::from("/tmp/systemd/user"));
    let commands = manager.hyprland_startup_commands();

    // One repair command validates, imports, and restarts in a single ordered process
    assert_eq!(
        commands,
        vec!["noticenterctl doctor repair-session --service-manager systemd".to_string()]
    );
    assert!(commands
        .iter()
        .all(|command| !command.contains("unset-environment")));
}

#[test]
fn environment_sync_commands_come_from_selected_backend() {
    let manager = ServiceManager::systemd_user(PathBuf::from("/tmp/systemd/user"));
    let vars = [
        ("WAYLAND_DISPLAY", "wayland-1".to_string()),
        ("XDG_RUNTIME_DIR", "/run/user/1000".to_string()),
        (
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/tmp/unixnotis-bus".to_string(),
        ),
        ("PATH", "/private/test/path".to_string()),
    ];

    // Both D-Bus activation and systemd receive the stable session bus address
    let with_dbus = manager.environment_sync_commands(&vars, true);
    assert_eq!(with_dbus.len(), 2);
    assert_eq!(with_dbus[0].program(), "dbus-update-activation-environment");
    assert_eq!(
        with_dbus[0].args(),
        &[
            "WAYLAND_DISPLAY",
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
        ]
    );
    assert_eq!(with_dbus[1].program(), "systemctl");
    assert_eq!(
        with_dbus[1].args(),
        &[
            "--user",
            "--no-pager",
            "import-environment",
            "WAYLAND_DISPLAY",
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
        ]
    );

    let without_dbus = manager.environment_sync_commands(&vars, false);
    assert_eq!(without_dbus.len(), 1);
    assert_eq!(without_dbus[0].program(), "systemctl");
    assert_eq!(
        without_dbus[0].args(),
        &[
            "--user",
            "--no-pager",
            "import-environment",
            "WAYLAND_DISPLAY",
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
        ]
    );
}

#[test]
fn environment_sync_omits_all_commands_when_no_allowed_variables_are_supplied() {
    let manager = ServiceManager::systemd_user(PathBuf::from("/tmp/systemd/user"));
    let vars = [("PATH", "/unrelated".to_string())];

    // An empty import-environment invocation means import the entire process environment
    assert!(manager.environment_sync_commands(&vars, true).is_empty());
    assert!(manager.environment_sync_commands(&vars, false).is_empty());
}
