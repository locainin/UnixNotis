use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::super::manifest::build_manifest;
use super::super::transaction::{
    commit_pending_release, install_release_generation_transaction, pending_release_exists,
    rollback_pending_release, stage_release_with_copy,
};
use super::install_release_generation;
use crate::actions::DaemonActivationReservation;
use crate::paths::InstallPaths;
use crate::service_manager::ServiceManager;

fn paths(root: &Path) -> InstallPaths {
    InstallPaths {
        repo_root: root.join("repo"),
        bin_dir: root.join("home").join(".local").join("bin"),
        service: ServiceManager::systemd_user(
            root.join("home")
                .join(".config")
                .join("systemd")
                .join("user"),
        ),
    }
}

#[test]
fn successful_install_switches_every_entrypoint_to_one_generation() {
    let root = crate::test_support::fs::unique_temp_path("release-transaction-success");
    let source = root.join("source");
    std::fs::create_dir_all(&source).expect("create binary source");
    let binaries = ["unixnotis-daemon", "unixnotis-center"]
        .into_iter()
        .map(str::to_string)
        .collect::<Vec<_>>();
    for binary in &binaries {
        write_test_binary(&source.join(binary), &format!("payload:{binary}"));
    }
    let paths = paths(&root);

    let generation =
        install_release_generation(&paths, &source, &binaries).expect("install release generation");

    let current = std::fs::read_link(paths.installed_current_link().expect("current path"))
        .expect("current release link");
    assert_eq!(current, Path::new("releases").join(&generation));
    for binary in &binaries {
        assert_eq!(
            std::fs::read_to_string(paths.bin_dir.join(binary)).expect("read linked binary"),
            format!("payload:{binary}")
        );
    }
    assert!(commit_pending_release(&paths).expect("commit pending release"));
    std::fs::remove_dir_all(root).expect("remove release transaction fixture");
}

#[test]
fn reused_generation_is_verified_before_activation() {
    let root = crate::test_support::fs::unique_temp_path("release-reuse");
    let source = root.join("source");
    let paths = paths(&root);
    std::fs::create_dir_all(&source).expect("create source");
    let binaries = ["unixnotis-daemon".to_string()];
    write_test_binary(&source.join(&binaries[0]), "original");
    let generation =
        install_release_generation(&paths, &source, &binaries).expect("publish generation");
    assert!(rollback_pending_release(&paths).expect("deactivate generation"));
    let binary = paths
        .installed_releases_dir()
        .expect("releases")
        .join(generation)
        .join("bin")
        .join(&binaries[0]);
    std::fs::write(binary, "changed!").expect("corrupt inactive generation");

    let error = install_release_generation(&paths, &source, &binaries)
        .expect_err("reuse must verify the existing binary");
    assert!(error.to_string().contains("digest mismatch"));
    assert!(!pending_release_exists(&paths).expect("no journal"));
    assert!(!paths
        .installed_current_link()
        .expect("current")
        .is_symlink());
    std::fs::remove_dir_all(root).expect("remove reuse fixture");
}

#[test]
fn service_restart_at_each_boundary_preserves_legacy_entrypoints() {
    let root = crate::test_support::fs::unique_temp_path("release-service-restart");
    let source = root.join("source");
    let paths = paths(&root);
    std::fs::create_dir_all(&source).expect("create binary source");
    std::fs::create_dir_all(&paths.bin_dir).expect("create legacy binary directory");
    let binaries = ["unixnotis-daemon", "unixnotis-center"]
        .into_iter()
        .map(str::to_string)
        .collect::<Vec<_>>();
    for binary in &binaries {
        write_test_binary(&source.join(binary), &format!("new:{binary}"));
        std::fs::write(paths.bin_dir.join(binary), format!("old:{binary}"))
            .expect("write legacy binary");
    }

    let reservation = DaemonActivationReservation::test_guard(std::sync::Arc::default());
    // A restart can happen before recovery, after journaling, or after links move
    for restart_at in 1..=3 {
        let mut checks = 0;
        let error = install_release_generation_transaction(
            &paths,
            &source,
            &binaries,
            &reservation,
            || {
                checks += 1;
                anyhow::ensure!(checks != restart_at, "daemon restarted");
                Ok(())
            },
        )
        .expect_err("failed service check must stop activation");

        assert!(format!("{error:#}").contains("daemon restarted"));
        for binary in &binaries {
            assert_eq!(
                std::fs::read_to_string(paths.bin_dir.join(binary)).expect("read restored binary"),
                format!("old:{binary}")
            );
        }
        assert!(!pending_release_exists(&paths).expect("no pending rollback should remain"));
    }
    std::fs::remove_dir_all(root).expect("remove release rollback fixture");
}

#[test]
fn durable_journal_precedes_the_first_live_entrypoint_mutation() {
    let root = crate::test_support::fs::unique_temp_path("release-journal-order");
    let source = root.join("source");
    let paths = paths(&root);
    std::fs::create_dir_all(&source).expect("create binary source");
    std::fs::create_dir_all(&paths.bin_dir).expect("create legacy binary directory");
    let binary = "unixnotis-daemon".to_string();
    write_test_binary(&source.join(&binary), "new generation");
    std::fs::write(paths.bin_dir.join(&binary), "legacy generation").expect("write legacy binary");
    let mut checks = 0;
    let held = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let reservation = DaemonActivationReservation::test_guard(held.clone());

    install_release_generation_transaction(
        &paths,
        &source,
        std::slice::from_ref(&binary),
        &reservation,
        || {
            assert!(held.load(std::sync::atomic::Ordering::Acquire));
            checks += 1;
            let metadata = std::fs::symlink_metadata(paths.bin_dir.join(&binary))
                .expect("inspect live entrypoint at reserved check");
            match checks {
                1 => {
                    assert!(!pending_release_exists(&paths).expect("inspect pre-recovery journal"));
                    assert!(
                        metadata.file_type().is_file(),
                        "service check must run before pending recovery"
                    );
                }
                2 => {
                    assert!(pending_release_exists(&paths).expect("inspect durable journal"));
                    assert!(
                        metadata.file_type().is_file(),
                        "journal must be durable before the legacy entrypoint moves"
                    );
                }
                3 => {
                    assert!(pending_release_exists(&paths).expect("inspect activation journal"));
                    assert!(
                        metadata.file_type().is_symlink(),
                        "entrypoint publication must finish before the generation switch check"
                    );
                }
                _ => panic!("unexpected reserved check {checks}"),
            }
            Ok(())
        },
    )
    .expect("install journal ordering generation");

    assert_eq!(checks, 3);
    assert!(paths
        .installed_current_link()
        .expect("current")
        .is_symlink());
    assert!(held.load(std::sync::atomic::Ordering::Acquire));
    drop(reservation);
    assert!(!held.load(std::sync::atomic::Ordering::Acquire));
    assert!(commit_pending_release(&paths).expect("commit journal ordering generation"));
    std::fs::remove_dir_all(root).expect("remove journal ordering fixture");
}

#[test]
fn failure_copying_any_binary_publishes_no_partial_generation() {
    for failed_index in 0..3 {
        let root = crate::test_support::fs::unique_temp_path(&format!(
            "release-copy-failure-{failed_index}"
        ));
        let source = root.join("source");
        std::fs::create_dir_all(&source).expect("create binary source");
        let sources = ["first", "middle", "final"]
            .into_iter()
            .map(|name| {
                let path = source.join(name);
                write_test_binary(&path, name);
                (name.to_string(), path)
            })
            .collect::<Vec<_>>();
        let manifest = build_manifest(&sources).expect("build test manifest");
        let paths = paths(&root);
        let mut copied = 0usize;

        let error = stage_release_with_copy(
            &paths,
            "copy-failure",
            &sources,
            &manifest,
            |source, destination| {
                if copied == failed_index {
                    return Err(anyhow::anyhow!("injected copy failure"));
                }
                copied = copied.saturating_add(1);
                unixnotis_core::filesystem::copy_file_atomic(source, destination)
                    .map_err(anyhow::Error::from)
            },
        )
        .expect_err("injected copy failure must abort staging");

        assert!(error.to_string().contains("stage release binary"));
        let entries = std::fs::read_dir(paths.installed_releases_dir().expect("releases path"))
            .expect("read releases directory")
            .collect::<Result<Vec<_>, _>>()
            .expect("collect releases directory");
        assert!(
            entries.is_empty(),
            "copy failure {failed_index} published partial release state"
        );
        std::fs::remove_dir_all(root).expect("remove copy failure fixture");
    }
}

#[test]
fn readiness_rollback_restores_the_complete_previous_generation() {
    let root = crate::test_support::fs::unique_temp_path("release-readiness-rollback");
    let source = root.join("source");
    std::fs::create_dir_all(&source).expect("create binary source");
    let binaries = ["unixnotis-daemon", "unixnotis-center"]
        .into_iter()
        .map(str::to_string)
        .collect::<Vec<_>>();
    for binary in &binaries {
        write_test_binary(&source.join(binary), &format!("old:{binary}"));
    }
    let paths = paths(&root);
    let old_generation =
        install_release_generation(&paths, &source, &binaries).expect("install old generation");
    commit_pending_release(&paths).expect("commit old generation");
    for binary in &binaries {
        write_test_binary(&source.join(binary), &format!("new:{binary}"));
    }
    install_release_generation(&paths, &source, &binaries)
        .expect("activate pending new generation");

    assert!(rollback_pending_release(&paths).expect("roll back failed readiness"));

    assert_eq!(
        std::fs::read_link(paths.installed_current_link().expect("current path"))
            .expect("restored current release"),
        Path::new("releases").join(old_generation)
    );
    for binary in &binaries {
        assert_eq!(
            std::fs::read_to_string(paths.bin_dir.join(binary)).expect("read restored binary"),
            format!("old:{binary}")
        );
    }
    std::fs::remove_dir_all(root).expect("remove readiness rollback fixture");
}

#[test]
fn recovery_finishes_when_current_was_restored_before_a_crash() {
    let root = crate::test_support::fs::unique_temp_path("release-idempotent-current-rollback");
    let source = root.join("source");
    std::fs::create_dir_all(&source).expect("create idempotent rollback source");
    let paths = paths(&root);
    let binary = "unixnotis-daemon".to_string();
    write_test_binary(&source.join(&binary), "old generation");
    let old_generation = install_release_generation(&paths, &source, std::slice::from_ref(&binary))
        .expect("install previous generation");
    commit_pending_release(&paths).expect("commit previous generation");
    write_test_binary(&source.join(&binary), "new generation");
    install_release_generation(&paths, &source, std::slice::from_ref(&binary))
        .expect("activate new generation");
    let previous_target = Path::new("releases").join(&old_generation);
    unixnotis_core::filesystem::replace_symlink_atomic(
        &paths.installed_current_link().expect("current path"),
        &previous_target,
    )
    .expect("simulate completed current-link rollback");

    assert!(rollback_pending_release(&paths).expect("finish idempotent rollback"));

    assert_eq!(
        std::fs::read_link(paths.installed_current_link().expect("current path"))
            .expect("retained previous generation"),
        previous_target
    );
    assert!(!pending_release_exists(&paths).expect("journal removed after recovery"));
    std::fs::remove_dir_all(root).expect("remove idempotent rollback fixture");
}

#[test]
fn readiness_rollback_refuses_a_previous_generation_that_changed_after_activation() {
    let root = crate::test_support::fs::unique_temp_path("release-rollback-revalidation");
    let source = root.join("source");
    std::fs::create_dir_all(&source).expect("create rollback revalidation source");
    let paths = paths(&root);
    let binary = "unixnotis-daemon".to_string();
    write_test_binary(&source.join(&binary), "old generation");
    let old_generation = install_release_generation(&paths, &source, std::slice::from_ref(&binary))
        .expect("install previous generation");
    commit_pending_release(&paths).expect("commit previous generation");
    write_test_binary(&source.join(&binary), "new generation");
    let new_generation = install_release_generation(&paths, &source, std::slice::from_ref(&binary))
        .expect("activate new generation");
    let old_binary = paths
        .installed_releases_dir()
        .expect("installed releases directory")
        .join(old_generation)
        .join("bin")
        .join(&binary);
    std::fs::write(old_binary, "corrupted old!").expect("corrupt previous generation");

    let error = rollback_pending_release(&paths)
        .expect_err("changed previous generation must not be reactivated");

    assert!(error
        .to_string()
        .contains("verify previous release generation before rollback"));
    assert_eq!(
        std::fs::read_link(paths.installed_current_link().expect("current path"))
            .expect("retain current generation"),
        Path::new("releases").join(new_generation)
    );
    assert!(pending_release_exists(&paths).expect("retain pending rollback journal"));
    std::fs::remove_dir_all(root).expect("remove rollback revalidation fixture");
}

#[test]
fn successful_commits_retain_only_current_and_previous_verified_generations() {
    let root = crate::test_support::fs::unique_temp_path("release-retention");
    let source = root.join("source");
    std::fs::create_dir_all(&source).expect("create retention source");
    let paths = paths(&root);
    let binary = "unixnotis-daemon".to_string();
    let mut generations = Vec::new();

    for payload in ["generation one", "generation two", "generation three"] {
        write_test_binary(&source.join(&binary), payload);
        let generation = install_release_generation(&paths, &source, std::slice::from_ref(&binary))
            .expect("install retention generation");
        assert!(commit_pending_release(&paths).expect("commit retention generation"));
        generations.push(generation);
    }

    let releases = paths
        .installed_releases_dir()
        .expect("installed releases directory");
    assert!(!releases.join(&generations[0]).exists());
    assert!(releases.join(&generations[1]).exists());
    assert!(releases.join(&generations[2]).exists());
    std::fs::remove_dir_all(root).expect("remove retention fixture");
}

#[test]
fn readiness_commit_revalidates_the_generation_before_discarding_rollback() {
    let root = crate::test_support::fs::unique_temp_path("release-commit-revalidation");
    let source = root.join("source");
    std::fs::create_dir_all(&source).expect("create revalidation source");
    let paths = paths(&root);
    let binary = "unixnotis-daemon".to_string();
    write_test_binary(&source.join(&binary), "generation payload");
    let generation = install_release_generation(&paths, &source, std::slice::from_ref(&binary))
        .expect("install pending generation");
    let installed_binary = paths
        .installed_releases_dir()
        .expect("installed releases directory")
        .join(generation)
        .join("bin")
        .join(&binary);
    std::fs::write(&installed_binary, "changed payload!!")
        .expect("corrupt pending generation after activation");

    assert!(commit_pending_release(&paths).is_err());
    assert!(rollback_pending_release(&paths).expect("pending rollback remains recoverable"));
    std::fs::remove_dir_all(root).expect("remove revalidation fixture");
}

fn write_test_binary(path: &Path, contents: &str) {
    std::fs::write(path, contents).expect("write release test binary");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .expect("make release test binary executable");
}
