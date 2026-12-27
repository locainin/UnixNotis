use std::fs;

use super::super::super::backends::sync_dinit;
use crate::system_tools::routing::use_fake_tool_bin;
use crate::test_support::TempDirGuard;
use crate::test_support::{test_env_lock, EnvGuard};

#[test]
fn dinit_sync_tolerates_an_unstarted_restart_before_starting_service() {
    let _environment = test_env_lock();
    let tools = TempDirGuard::new("dinit-sync");
    let log = tools.path().join("commands.log");
    tools.write_executable(
        "dinitctl",
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nif [ \"$2\" = \"restart\" ]; then exit 1; fi\nexit 0\n",
            log.display()
        ),
    );
    let _wayland = EnvGuard::set("WAYLAND_DISPLAY", "wayland-1");
    let _runtime = EnvGuard::set("XDG_RUNTIME_DIR", "/run/user/1000");
    let _display = EnvGuard::remove("DISPLAY");
    let _desktop = EnvGuard::remove("XDG_CURRENT_DESKTOP");
    let _session_type = EnvGuard::remove("XDG_SESSION_TYPE");
    let _session_desktop = EnvGuard::remove("XDG_SESSION_DESKTOP");
    let _bus = EnvGuard::remove("DBUS_SESSION_BUS_ADDRESS");
    let _tools = use_fake_tool_bin(tools.path());

    sync_dinit().expect("synchronize dinit environment");

    let calls = fs::read_to_string(log).expect("read dinit command log");
    assert!(calls.contains("--user setenv WAYLAND_DISPLAY XDG_RUNTIME_DIR"));
    assert!(!calls.contains("DBUS_SESSION_BUS_ADDRESS"));
    assert!(!calls.contains("XDG_CURRENT_DESKTOP"));
    assert!(calls.contains("--user restart --ignore-unstarted unixnotis-daemon"));
    assert!(calls.contains("--user start unixnotis-daemon"));
}
