use super::super::command::follow_debug_logs;
use super::super::journal::{
    follow_user_unit_logs, journal_has_user_unit_logs, journalctl_is_available,
};
use crate::system_tools::routing::use_fake_tool_bin;
use crate::test_support::{test_env_lock, EnvGuard, TempDirGuard};
use std::fs;

#[test]
fn journalctl_availability_tracks_executable_status() {
    let _lock = test_env_lock();
    let root = TempDirGuard::new("availability");
    root.write_executable("journalctl", "#!/bin/sh\nexit 0\n");
    let _tools = use_fake_tool_bin(&root.path);

    assert!(journalctl_is_available());

    root.write_executable("journalctl", "#!/bin/sh\nexit 3\n");

    assert!(!journalctl_is_available());
}

#[test]
fn journal_probe_reports_user_unit_presence_from_exit_status() {
    let _lock = test_env_lock();
    let root = TempDirGuard::new("probe");
    root.write_executable("journalctl", "#!/bin/sh\nexit 0\n");
    let _tools = use_fake_tool_bin(&root.path);

    assert!(journal_has_user_unit_logs("unixnotis-daemon.service").expect("probe success"));

    root.write_executable("journalctl", "#!/bin/sh\nexit 7\n");

    assert!(!journal_has_user_unit_logs("unixnotis-daemon.service").expect("probe failure"));
}

#[test]
fn journal_follow_returns_error_for_nonzero_journalctl_exit() {
    let _lock = test_env_lock();
    let root = TempDirGuard::new("follow-failure");
    root.write_executable("journalctl", "#!/bin/sh\nexit 11\n");
    let _tools = use_fake_tool_bin(&root.path);

    let error = follow_user_unit_logs("unixnotis-daemon.service").expect_err("follow should fail");

    assert!(error.to_string().contains("journalctl exited with status"));
}

#[test]
fn follow_debug_logs_requires_journalctl_on_path() {
    let _lock = test_env_lock();
    let root = TempDirGuard::new("missing");
    let _tools = use_fake_tool_bin(&root.path);
    let _unit = EnvGuard::remove("UNIXNOTIS_DAEMON_UNIT");

    let error = follow_debug_logs().expect_err("missing journalctl should fail");

    assert!(error.to_string().contains("journalctl is not available"));
}

#[test]
fn follow_debug_logs_rejects_missing_user_unit_logs_before_following() {
    let _lock = test_env_lock();
    let root = TempDirGuard::new("no-logs");
    root.write_executable(
        "journalctl",
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then exit 0; fi\nexit 4\n",
    );
    let _tools = use_fake_tool_bin(&root.path);
    let _unit = EnvGuard::set("UNIXNOTIS_DAEMON_UNIT", "custom.service");

    let error = follow_debug_logs().expect_err("missing unit logs should fail");

    assert!(error.to_string().contains("custom.service"));
    assert!(error.to_string().contains("debug panel open will continue"));
}

#[test]
fn follow_debug_logs_runs_probe_then_follow_for_available_unit() {
    let _lock = test_env_lock();
    let root = TempDirGuard::new("follow-success");
    let calls = root.path.join("calls");
    root.write_executable(
        "journalctl",
        &format!("#!/bin/sh\nprintf '%s\\n' \"$*\" >> {calls:?}\nexit 0\n"),
    );
    let _tools = use_fake_tool_bin(&root.path);
    let _unit = EnvGuard::set("UNIXNOTIS_DAEMON_UNIT", "custom.service");

    follow_debug_logs().expect("follow should succeed");

    let calls = fs::read_to_string(calls).expect("read journalctl calls");
    assert!(calls.contains("--version"));
    assert!(calls.contains("--user --no-pager --lines=1 --unit=custom.service -o cat"));
    assert!(calls.contains("--user -f --unit=custom.service -o cat"));
}

#[test]
fn journalctl_lookup_ignores_inherited_path_entries() {
    let _lock = test_env_lock();
    let root = TempDirGuard::new("path-hijack");
    let marker = root.path.join("marker");
    root.write_executable(
        "journalctl",
        &format!("#!/bin/sh\nprintf hit > {marker:?}\nexit 0\n"),
    );
    let _path = EnvGuard::set("PATH", &root.path);
    let empty_tools = TempDirGuard::new("trusted-empty");
    let _tools = use_fake_tool_bin(&empty_tools.path);

    assert!(!journalctl_is_available());
    assert!(!marker.exists());
}
