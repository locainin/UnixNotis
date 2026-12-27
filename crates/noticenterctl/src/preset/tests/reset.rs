use std::fs;
use std::io::Cursor;

use super::super::reset::{confirm_reset, run_reset_config};
use crate::test_support::{test_env_lock, EnvGuard, TempDirGuard};

#[test]
fn confirmation_accepts_yes_and_defaults_to_no() {
    assert!(confirm_reset(&mut Cursor::new("yes\n"), true).expect("read yes"));
    assert!(!confirm_reset(&mut Cursor::new("\n"), true).expect("read default"));
}

#[test]
fn noninteractive_confirmation_fails_closed() {
    let error = confirm_reset(&mut Cursor::new("yes\n"), false).expect_err("require --yes");
    assert!(error.to_string().contains("--yes"));
}

#[test]
fn yes_mode_executes_reset_and_creates_shared_settings() {
    let _lock = test_env_lock();
    let root = TempDirGuard::new("reset");
    let _xdg = EnvGuard::set("XDG_CONFIG_HOME", &root.path);
    let config_dir = root.create_dir("unixnotis");
    fs::write(config_dir.join("config.toml"), "custom = true\n").expect("seed config");

    run_reset_config(true).expect("--yes reset should execute");

    assert!(config_dir.join("installer.toml").is_file());
    let config = fs::read_to_string(config_dir.join("config.toml")).expect("read reset config");
    toml::from_str::<unixnotis_core::Config>(&config).expect("reset config should parse");
    for (name, expected) in [
        ("base.css", unixnotis_core::DEFAULT_BASE_CSS),
        ("panel.css", unixnotis_core::DEFAULT_PANEL_CSS),
        ("popup.css", unixnotis_core::DEFAULT_POPUP_CSS),
        ("widgets.css", unixnotis_core::DEFAULT_WIDGETS_CSS),
        ("media.css", unixnotis_core::DEFAULT_MEDIA_CSS),
    ] {
        assert_eq!(
            fs::read_to_string(config_dir.join(name)).expect("read reset stylesheet"),
            expected,
            "reset must restore {name}"
        );
    }
    assert!(fs::read_dir(&config_dir)
        .expect("read reset directory")
        .filter_map(Result::ok)
        .any(|entry| entry.file_name().to_string_lossy().starts_with("Backup-")));
}

#[test]
fn yes_mode_rejects_invalid_settings_without_changes() {
    assert_reset_refused(|root| {
        root.write("unixnotis/installer.toml", "[backups\n");
    });
}

#[test]
fn yes_mode_rejects_non_file_settings_without_changes() {
    assert_reset_refused(|root| {
        root.create_dir("unixnotis/installer.toml");
    });
}

fn assert_reset_refused(seed_settings: impl FnOnce(&TempDirGuard)) {
    let _lock = test_env_lock();
    let root = TempDirGuard::new("invalid-settings");
    let _xdg = EnvGuard::set("XDG_CONFIG_HOME", &root.path);
    let config = root.write("unixnotis/config.toml", "custom config\n");
    seed_settings(&root);

    let error = run_reset_config(true).expect_err("invalid settings must fail");

    assert!(error.to_string().contains("installer settings"));
    assert_eq!(
        fs::read(config).expect("read config after reset"),
        b"custom config\n"
    );
    assert!(
        !fs::read_dir(root.path.join("unixnotis"))
            .expect("read reset directory")
            .any(|entry| entry
                .expect("read directory entry")
                .file_name()
                .to_string_lossy()
                .starts_with("Backup-")),
        "invalid settings must not create a backup"
    );
}
