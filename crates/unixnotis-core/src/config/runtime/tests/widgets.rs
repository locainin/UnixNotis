use super::*;
use crate::test_support::{test_env_lock, unique_temp_path, EnvGuard};
use crate::CommandSpec;
use std::fs;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

fn write_fake_program(dir: &std::path::Path, name: &str) {
    let path = dir.join(name);
    fs::write(&path, "#!/bin/sh\nexit 0\n").expect("fake program should be writable");

    #[cfg(unix)]
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
        .expect("fake program should be executable");
}

#[test]
fn custom_volume_without_watch_stays_config_owned() {
    let mut volume = SliderWidgetConfig {
        get_cmd: CommandSpec::direct("custom-volume-get", [] as [&str; 0]),
        set_cmd: CommandSpec::direct("custom-volume-set", ["{value}"]),
        toggle_cmd: None,
        ..SliderWidgetConfig::default()
    };

    apply_volume_backend(&mut volume);

    assert!(volume.watch_cmd.is_none());
}

#[test]
fn partial_stock_volume_commands_keep_their_backend() {
    let _guard = test_env_lock();
    let root = unique_temp_path("partial-stock-volume");
    fs::create_dir_all(&root).expect("fake bin dir");
    write_fake_program(&root, "pactl");
    let _path = EnvGuard::set("PATH", &root);

    let cases = [
        SliderWidgetConfig {
            get_cmd: CommandSpec::direct("custom", ["get"]),
            ..SliderWidgetConfig::default()
        },
        SliderWidgetConfig {
            set_cmd: CommandSpec::direct("custom", ["set", "{value}"]),
            ..SliderWidgetConfig::default()
        },
        SliderWidgetConfig {
            toggle_cmd: Some(CommandSpec::direct("custom", ["toggle"])),
            ..SliderWidgetConfig::default()
        },
    ];

    for mut volume in cases {
        let original_get = volume.get_cmd.clone();
        let original_set = volume.set_cmd.clone();
        let original_toggle = volume.toggle_cmd.clone();
        let original_watch = volume.watch_cmd.clone();
        apply_volume_backend(&mut volume);

        assert_eq!(volume.get_cmd, original_get);
        assert_eq!(volume.set_cmd, original_set);
        assert_eq!(volume.toggle_cmd, original_toggle);
        assert_eq!(volume.watch_cmd, original_watch);
    }

    let _ = fs::remove_dir_all(root);
}

#[test]
fn reloading_volume_detects_tools_installed_or_removed_in_place() {
    let _guard = test_env_lock();
    let root = unique_temp_path("audio-backends");
    fs::create_dir(&root).expect("fake bin dir");
    let _path = EnvGuard::set("PATH", &root);
    let load = || {
        let mut volume = SliderWidgetConfig::default();
        apply_volume_backend(&mut volume);
        volume
    };

    assert!(!load().enabled);
    write_fake_program(&root, "pactl");
    let fallback = load();
    assert!(fallback.enabled);
    assert_eq!(fallback.get_cmd, SliderWidgetConfig::pactl_get());
    assert_eq!(fallback.set_cmd, SliderWidgetConfig::pactl_set());
    assert_eq!(
        fallback.toggle_cmd,
        Some(SliderWidgetConfig::pactl_toggle())
    );
    assert_eq!(fallback.watch_cmd, Some(SliderWidgetConfig::pactl_watch()));

    write_fake_program(&root, "wpctl");
    let volume = load();
    assert!(volume.enabled);
    assert_eq!(volume.get_cmd, SliderWidgetConfig::wpctl_get());
    assert_eq!(volume.set_cmd, SliderWidgetConfig::wpctl_set());
    assert_eq!(volume.watch_cmd, Some(SliderWidgetConfig::pactl_watch()));

    // A watcher from a removed backend must not survive the next reload
    fs::remove_file(root.join("pactl")).expect("remove pactl");
    assert!(load().watch_cmd.is_none());
    fs::remove_file(root.join("wpctl")).expect("remove wpctl");
    assert!(!load().enabled);
    fs::remove_dir(root).expect("remove fixture");
}

#[test]
fn explicit_watch_is_preserved_when_pactl_is_missing() {
    let _guard = test_env_lock();
    let root = unique_temp_path("explicit-watch-no-pactl");
    fs::create_dir_all(&root).expect("fake bin dir");
    write_fake_program(&root, "wpctl");
    let _path = EnvGuard::set("PATH", &root);

    let mut volume = SliderWidgetConfig {
        watch_cmd: Some(CommandSpec::direct("wpctl", ["subscribe"])),
        ..SliderWidgetConfig::default()
    };
    apply_volume_backend(&mut volume);

    assert_eq!(
        volume.watch_cmd,
        Some(CommandSpec::direct("wpctl", ["subscribe"]))
    );

    let _ = fs::remove_dir_all(root);
}

#[test]
fn missing_audio_tools_remove_only_unavailable_volume_cells() {
    let _guard = test_env_lock();
    let empty = unique_temp_path("missing-volume-layout");
    fs::create_dir(&empty).expect("empty search path");
    let _path = EnvGuard::set("PATH", &empty);
    let layout = r#"[widgets]
        rows = [[{ group = "sound", rows = [[{ widget = "volume", span = 2 }]] }, "stat.cpu"]]"#;
    let config = crate::Config::parse(layout).expect("layout without audio tools");
    assert!(!config.widgets.volume.enabled);
    assert_eq!(
        config.widgets.rows,
        [vec![crate::WidgetCell::Name("stat.cpu".into())]]
    );
    let disabled = format!("{layout}\n[widgets.volume]\nenabled=false");
    let error = crate::Config::parse(&disabled).expect_err("explicitly disabled cell");
    assert!(error.to_string().contains("disabled"));
    write_fake_program(&empty, "wpctl");
    let restored = crate::Config::parse(layout).expect("audio backend restored");
    assert_eq!(restored.widgets.rows[0].len(), 2);
    fs::remove_dir_all(empty).expect("remove fixture");
}
