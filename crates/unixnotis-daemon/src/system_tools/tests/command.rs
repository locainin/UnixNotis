use super::super::{command, program_path, routing::use_fake_tool_bin, tokio_command};
use crate::test_support::TempRoot;
use std::fs;
use std::os::unix::fs::PermissionsExt;

fn fake_tool(name: &str) -> TempRoot {
    let root = TempRoot::new("system-tools");
    let path = root.join(name);
    fs::write(&path, "#!/bin/sh\nexit 0\n").expect("write tool");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod tool");
    root
}

#[test]
fn trusted_std_command_uses_explicit_test_fake_bin() {
    let root = fake_tool("systemctl");
    let _tools = use_fake_tool_bin(root.path());

    let status = command("systemctl")
        .expect("trusted systemctl")
        .status()
        .expect("run fake systemctl");

    assert!(status.success());
}

#[tokio::test]
async fn trusted_tokio_command_uses_explicit_test_fake_bin() {
    let root = fake_tool("pgrep");
    let _tools = use_fake_tool_bin(root.path());

    let status = tokio_command("pgrep")
        .expect("trusted pgrep")
        .status()
        .await
        .expect("run fake pgrep");

    assert!(status.success());
}

#[test]
fn trusted_program_path_rejects_path_like_names() {
    let root = fake_tool("kill");
    let _tools = use_fake_tool_bin(root.path());

    let error = program_path("./kill").expect_err("path-like program should be rejected");

    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}
