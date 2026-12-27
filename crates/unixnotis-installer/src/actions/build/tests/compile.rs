use crate::test_support::action::{test_context, test_paths};
use crate::test_support::fs::unique_temp_path as test_root;
use std::fs;

use crate::model::ActionMode;

use super::{add_binary_targets, run_build};

#[test]
fn source_build_selects_binary_targets_instead_of_assuming_package_names() {
    let mut command = std::process::Command::new("cargo");
    command.args(["build", "--release"]);

    add_binary_targets(
        &mut command,
        &["runtime-package".to_string(), "runtime-helper".to_string()],
    );

    let args = command
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    assert_eq!(
        args,
        [
            "build",
            "--release",
            "--bin",
            "runtime-package",
            "--bin",
            "runtime-helper"
        ]
    );
    assert!(!args.iter().any(|arg| arg == "-p"));
}

#[test]
fn run_build_accepts_complete_release_archive_without_cargo() {
    let root = test_root("release-build-complete");
    write_fake_release_archive(&root, true);
    let paths = test_paths(&root);
    let mut ctx = test_context(&paths, ActionMode::Install);

    run_build(&mut ctx).expect("complete release archive should prepare binaries");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn run_build_rejects_release_archive_with_missing_bundled_binary() {
    let root = test_root("release-build-missing");
    write_fake_release_archive(&root, false);
    let paths = test_paths(&root);
    let mut ctx = test_context(&paths, ActionMode::Install);

    let err = run_build(&mut ctx).expect_err("missing binary should fail");

    // Archive installs must stop before copying files when the bundle is incomplete
    assert!(err.to_string().contains("missing bundled release binaries"));

    let _ = fs::remove_dir_all(root);
}

fn write_fake_release_archive(root: &std::path::Path, complete: bool) {
    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).expect("release bin dir");
    fs::write(
        root.join("unixnotis-release.json"),
        r#"{"version":"1.0.0","binaries":["unixnotis-daemon","unixnotis-popups","unixnotis-center","noticenterctl"]}"#,
    )
    .expect("release manifest");

    let binaries = if complete {
        [
            "unixnotis-daemon",
            "unixnotis-popups",
            "unixnotis-center",
            "noticenterctl",
        ]
        .as_slice()
    } else {
        ["unixnotis-daemon", "unixnotis-popups", "unixnotis-center"].as_slice()
    };

    for binary in binaries {
        fs::write(bin_dir.join(binary), format!("release:{binary}")).expect("release binary");
    }
}
