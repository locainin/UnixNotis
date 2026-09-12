use super::super::{validate_session_bus_address, SESSION_ENVIRONMENT_VARIABLES};

#[test]
fn session_environment_allowlist_preserves_bus_without_importing_shell_state() {
    let variables = SESSION_ENVIRONMENT_VARIABLES;
    assert_eq!(
        variables,
        &[
            "WAYLAND_DISPLAY",
            "DISPLAY",
            "XDG_RUNTIME_DIR",
            "XDG_CURRENT_DESKTOP",
            "XDG_SESSION_TYPE",
            "XDG_SESSION_DESKTOP",
            "DBUS_SESSION_BUS_ADDRESS",
        ],
        "session publication must use an explicit allowlist that includes the shared bus"
    );
}

#[test]
fn persisted_session_bus_address_must_match_the_standard_user_bus() {
    assert!(validate_session_bus_address("unix:path=/run/user/1000/bus", 1000).is_ok());

    let error = validate_session_bus_address("unix:path=/tmp/transient-bus", 1000)
        .expect_err("transient bus must be rejected");
    assert_eq!(
        error.to_string(),
        "refusing to persist nonstandard session bus address: unix:path=/tmp/transient-bus"
    );
}
