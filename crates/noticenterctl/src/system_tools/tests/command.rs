use super::super::{command, command_from_spec, routing::use_fake_tool_bin};
use crate::test_support::TempDirGuard;
use unixnotis_core::CommandSpec;

#[test]
fn trusted_command_uses_explicit_test_fake_bin() {
    let root = TempDirGuard::new("fake-bin");
    root.write_executable("journalctl", "#!/bin/sh\nexit 0\n");
    let _tools = use_fake_tool_bin(&root.path);

    let status = command("journalctl")
        .expect("trusted journalctl")
        .status()
        .expect("run fake journalctl");

    assert!(status.success());
}

#[test]
fn trusted_command_rejects_program_names_with_path_separators() {
    let root = TempDirGuard::new("separator");
    root.write_executable("tool", "#!/bin/sh\nexit 0\n");
    let _tools = use_fake_tool_bin(&root.path);

    let error = command("./tool").expect_err("path-like program should be rejected");

    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn typed_command_preserves_literal_arguments_and_environment() {
    let root = TempDirGuard::new("typed");
    root.write_executable("printf", "#!/bin/sh\nexit 0\n");
    let _tools = use_fake_tool_bin(&root.path);
    let spec = CommandSpec::direct("printf", ["battery|charging"])
        .with_env("WIDGET_MODE", "literal value");

    let command = command_from_spec(&spec).expect("typed trusted command");

    assert_eq!(
        command.get_args().collect::<Vec<_>>(),
        vec![std::ffi::OsStr::new("battery|charging")]
    );
    assert_eq!(
        command
            .get_envs()
            .find(|(name, _)| *name == "WIDGET_MODE")
            .and_then(|(_, value)| value),
        Some(std::ffi::OsStr::new("literal value"))
    );
}

#[test]
fn typed_trusted_command_rejects_shell_mode() {
    let error = command_from_spec(&CommandSpec::shell("printf unsafe"))
        .expect_err("trusted tools must not invoke a shell");

    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
}

#[test]
fn tokio_command_preserves_the_resolved_path_arguments_and_environment() {
    let root = TempDirGuard::new("async-command");
    root.write_executable("probe", "#!/bin/sh\nexit 0\n");
    let _tools = use_fake_tool_bin(&root.path);
    let spec = CommandSpec::direct("probe", ["two words"]).with_env("FIELD", "literal");
    let cmd = super::super::tokio_command_from_spec(&spec).expect("async tool");
    let cmd = cmd.as_std();
    assert_eq!(cmd.get_program(), root.path.join("probe"));
    assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["two words"]);
    assert_eq!(
        cmd.get_envs().next(),
        Some(("FIELD".as_ref(), Some("literal".as_ref())))
    );
}
