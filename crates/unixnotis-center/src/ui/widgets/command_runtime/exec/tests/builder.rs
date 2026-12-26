use std::path::Path;

use super::{
    build_command, log_shell_fallback_once, resolve_direct_program_from_root,
    set_command_config_dir, shell_fallback_cache, SHELL_FALLBACK_CACHE_LIMIT,
};
use crate::test_support::configure_command_test_root;
use unixnotis_core::CommandSpec;

#[test]
fn resolve_simple_program_roots_relative_script_paths_in_config_dir() {
    let config_dir = Path::new("/tmp/demo/unixnotis");

    assert_eq!(
        resolve_direct_program_from_root(Some(config_dir), Path::new("scripts/demo-widget")),
        config_dir.join("scripts/demo-widget")
    );
}

#[test]
fn resolve_simple_program_roots_dot_and_explicit_relative_paths() {
    let config_dir = Path::new("/tmp/demo/unixnotis");

    assert_eq!(
        resolve_direct_program_from_root(Some(config_dir), Path::new(".")),
        config_dir
    );
    assert_eq!(
        resolve_direct_program_from_root(Some(config_dir), Path::new("./scripts/probe")),
        config_dir.join("scripts/probe")
    );
}

#[test]
fn resolve_simple_program_blocks_parent_traversal_paths() {
    let config_dir = Path::new("/tmp/demo/unixnotis");

    assert_eq!(
        resolve_direct_program_from_root(Some(config_dir), Path::new("../outside-script")),
        config_dir.join(".unixnotis-blocked-command-path")
    );
}

#[test]
fn nested_parent_traversal_is_blocked_after_normal_components() {
    let config_dir = Path::new("/tmp/demo/unixnotis");
    assert_eq!(
        resolve_direct_program_from_root(
            Some(config_dir),
            Path::new("scripts/../../outside-script")
        ),
        config_dir.join(".unixnotis-blocked-command-path")
    );
}

#[test]
fn command_config_root_reports_matching_and_conflicting_initialization() {
    let active_root = configure_command_test_root();
    assert!(set_command_config_dir(&active_root));
    assert!(!set_command_config_dir(&active_root.join("different-root")));
}

#[test]
fn shell_fallback_state_is_stable_deduplicated_and_bounded() {
    let cache = shell_fallback_cache();

    let unique = format!("printf builder-cache-{} | true", std::process::id());
    assert!(log_shell_fallback_once(&unique));
    assert!(!log_shell_fallback_once(&unique));

    for index in 0..=SHELL_FALLBACK_CACHE_LIMIT {
        let _ = log_shell_fallback_once(&format!(
            "printf builder-cache-{}-{index} | true",
            std::process::id()
        ));
    }
    let length = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .len();
    assert!(length <= SHELL_FALLBACK_CACHE_LIMIT);
}

#[test]
fn shell_commands_use_the_active_config_directory() {
    let root = configure_command_test_root();
    let command = build_command(
        &CommandSpec::shell(". ./lib/common.sh"),
        std::process::Stdio::piped(),
    );
    assert_eq!(command.get_current_dir(), Some(root.as_path()));
}

#[test]
fn loader_environment_and_command_cwd_share_the_same_config_root() {
    let config_dir = configure_command_test_root();
    let command = build_command(
        &CommandSpec::direct("scripts/probe", [] as [&str; 0])
            .with_env("LD_PRELOAD", "./assets/libprobe.so"),
        std::process::Stdio::piped(),
    );
    let preload = command
        .get_envs()
        .find(|(name, _)| *name == "LD_PRELOAD")
        .and_then(|(_, value)| value)
        .expect("LD_PRELOAD assignment");

    assert_eq!(command.get_current_dir(), Some(config_dir.as_path()));
    assert_eq!(preload, "./assets/libprobe.so");
}
