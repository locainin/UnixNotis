use super::super::block::{HYPR_BOOTSTRAP_END, HYPR_BOOTSTRAP_START};
use super::super::{ensure_hyprland_autostart, remove_hyprland_autostart};
use crate::app::events::UiMessage;
use crate::model::ActionMode;
use crate::test_support::action::{context_with_logs, test_context, test_paths};
use crate::test_support::env::EnvGuard;
use crate::test_support::fs::unique_temp_path as test_root;
use std::fs;
use std::os::unix::fs::symlink;

#[test]
fn hyprland_autostart_supports_config_symlink_to_regular_file_inside_home() {
    let _lock = crate::test_support::env::test_env_lock();
    let root = test_root("hyprland-config-symlink");
    let home = root.join("home");
    let config_home = home.join("xdg");
    let hypr_dir = config_home.join("hypr");
    let config_link = hypr_dir.join("hyprland.lua");
    let target = home.join("dotfiles").join("hyprland.lua");
    fs::create_dir_all(&hypr_dir).expect("hypr dir");
    fs::create_dir_all(target.parent().expect("dotfile parent")).expect("dotfile dir");
    fs::write(&target, "-- retained\n").expect("hypr target");
    symlink(&target, &config_link).expect("config symlink");
    let _home = EnvGuard::set("HOME", &home);
    let _xdg = EnvGuard::set("XDG_CONFIG_HOME", &config_home);
    let paths = test_paths(&root);
    let (mut ctx, rx) = context_with_logs(&paths, ActionMode::Install);

    ensure_hyprland_autostart(&mut ctx);

    let installed = fs::read_to_string(&target).expect("updated dotfile target");
    assert!(installed.starts_with("-- retained\n"));
    assert!(installed.contains(HYPR_BOOTSTRAP_START));
    assert!(fs::symlink_metadata(&config_link)
        .expect("config link remains")
        .file_type()
        .is_symlink());
    remove_hyprland_autostart(&mut ctx);
    assert_eq!(
        fs::read_to_string(&target).expect("cleaned dotfile target"),
        "-- retained\n"
    );
    let logs = rx.try_iter().collect::<Vec<_>>();
    assert!(logs.iter().any(|message| matches!(
        message,
        UiMessage::Worker(crate::app::events::WorkerEvent::LogLine(line))
            if line.contains("Updated Hyprland config")
    )));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn ensure_hyprland_autostart_rejects_config_symlink_outside_home() {
    let _lock = crate::test_support::env::test_env_lock();
    let root = test_root("hyprland-config-outside-home");
    let home = root.join("home");
    let config_home = home.join("xdg");
    let hypr_dir = config_home.join("hypr");
    let config_link = hypr_dir.join("hyprland.lua");
    let outside = root.join("outside.lua");
    fs::create_dir_all(&hypr_dir).expect("hypr dir");
    fs::write(&outside, "-- protected\n").expect("outside config");
    symlink(&outside, &config_link).expect("config symlink");
    let _home = EnvGuard::set("HOME", &home);
    let _xdg = EnvGuard::set("XDG_CONFIG_HOME", &config_home);
    let paths = test_paths(&root);
    let (mut ctx, rx) = context_with_logs(&paths, ActionMode::Install);

    ensure_hyprland_autostart(&mut ctx);

    assert_eq!(
        fs::read_to_string(&outside).expect("outside config remains"),
        "-- protected\n"
    );
    let logs = rx.try_iter().collect::<Vec<_>>();
    assert!(logs.iter().any(|message| matches!(
        message,
        UiMessage::Worker(crate::app::events::WorkerEvent::LogLine(line))
            if line.contains("outside the home directory")
    )));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cleanup_preserves_malformed_lua_and_strips_valid_hyprlang() {
    let _lock = crate::test_support::env::test_env_lock();
    let root = test_root("hyprland-remove-block");
    let config_home = root.join("xdg");
    let hypr_dir = config_home.join("hypr");
    let config_path = hypr_dir.join("hyprland.conf");
    fs::create_dir_all(&hypr_dir).expect("hypr dir");
    fs::write(
        &config_path,
        format!("before\n{HYPR_BOOTSTRAP_START}\nexec-once = foo\n{HYPR_BOOTSTRAP_END}\nafter\n"),
    )
    .expect("hypr config");
    let _xdg = EnvGuard::set("XDG_CONFIG_HOME", &config_home);
    let paths = test_paths(&root);
    // A nested marker leaves the active Lua config ambiguous, even if the old config is valid
    let lua_path = hypr_dir.join("hyprland.lua");
    let lua = format!(
        "-- {HYPR_BOOTSTRAP_START}\nmanual()\n-- {HYPR_BOOTSTRAP_START}\n-- {HYPR_BOOTSTRAP_END}\n"
    );
    fs::write(&lua_path, &lua).expect("malformed Lua config");
    ensure_hyprland_autostart(&mut test_context(&paths, ActionMode::Install));
    assert_eq!(
        fs::read_to_string(&lua_path).expect("Lua after install"),
        lua
    );

    let mut ctx = test_context(&paths, ActionMode::Uninstall);

    remove_hyprland_autostart(&mut ctx);
    assert_eq!(
        fs::read_to_string(&lua_path).expect("Lua after uninstall"),
        lua
    );

    assert_eq!(
        fs::read_to_string(&config_path).expect("hypr config remains"),
        "before\nafter\n"
    );
    let _ = fs::remove_dir_all(&root);
}
