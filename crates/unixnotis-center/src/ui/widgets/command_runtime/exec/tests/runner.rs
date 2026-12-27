use std::io;
use std::time::Duration;

use crate::test_support::configure_command_test_root;
use unixnotis_core::CommandSpec;

use super::{build_command_runtime, run_command_with_timeout};

#[test]
fn blocking_runner_preserves_literal_direct_arguments() {
    configure_command_test_root();
    let command = CommandSpec::direct("printf", ["battery|charging"]);

    let output = run_command_with_timeout(&command, Duration::ZERO, None)
        .expect("run direct command without a deadline");

    assert!(output.status.success());
    assert_eq!(output.stdout, b"battery|charging");
}

#[test]
fn asynchronous_runner_preserves_stdout_and_stderr() {
    configure_command_test_root();
    let runtime = build_command_runtime().expect("build command runtime");
    let command = CommandSpec::shell("printf output; printf error >&2");

    let output = run_command_with_timeout(&command, Duration::from_secs(1), Some(&runtime))
        .expect("run command with Tokio pipe draining");

    assert!(output.status.success());
    assert_eq!(output.stdout, b"output");
    assert_eq!(output.stderr, b"error");
}

#[test]
fn blocking_runner_terminates_a_command_after_its_deadline() {
    configure_command_test_root();
    let command = CommandSpec::shell("sleep 2");

    let error = run_command_with_timeout(&command, Duration::from_millis(20), None)
        .expect_err("blocking command should time out");

    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
}

#[test]
fn asynchronous_runner_terminates_a_command_after_its_deadline() {
    configure_command_test_root();
    let runtime = build_command_runtime().expect("build command runtime");
    let command = CommandSpec::shell("sleep 2");

    let error = run_command_with_timeout(&command, Duration::from_millis(20), Some(&runtime))
        .expect_err("asynchronous command should time out");

    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
}

#[test]
fn capture_workers_receive_the_config_root_and_direct_environment() {
    let root = configure_command_test_root()
        .canonicalize()
        .expect("existing root");
    let runtime = build_command_runtime().expect("command runtime");
    let command = CommandSpec::direct("sh", ["-c", "printf '%s\\n' \"$TEST_VALUE\"; pwd -P"])
        .with_env("TEST_VALUE", "value with spaces");
    for worker in [None, Some(&runtime)] {
        let output = run_command_with_timeout(&command, Duration::from_secs(2), worker)
            .expect("capture command");
        assert!(output.status.success());
        let mut expected = b"value with spaces\n".to_vec();
        expected.extend_from_slice(root.as_os_str().as_encoded_bytes());
        expected.push(b'\n');
        assert_eq!(output.stdout, expected);
    }
}
