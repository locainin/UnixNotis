use crate::css_check::fixtures::TempDirGuard;
use std::fs;

use super::load_config_for_path;
use crate::config_path::ConfigPathSource;
use crate::test_support::{test_env_lock, EnvGuard};

#[test]
fn explicit_existing_config_is_loaded_instead_of_the_default() {
    let root = TempDirGuard::new("explicit");
    let config_path = root.path().join("config.toml");
    fs::write(&config_path, "[panel]\nwidth = 517\n").expect("write command config");

    let loaded = load_config_for_path(&config_path, ConfigPathSource::Cli)
        .expect("load explicit command config");

    assert_eq!(loaded.config.panel.width, 517);
}

#[test]
fn malformed_existing_config_is_rejected_without_default_fallback() {
    let root = TempDirGuard::new("malformed");
    let config_path = root.path().join("config.toml");
    fs::write(&config_path, "[panel\nwidth = 517").expect("write malformed command config");

    let error = load_config_for_path(&config_path, ConfigPathSource::Cli)
        .expect_err("reject malformed explicit config");

    assert!(error.to_string().contains("load active config"));
}

#[test]
fn explicit_missing_config_is_rejected() {
    let root = TempDirGuard::new("missing-cli");
    let config_path = root.path().join("missing.toml");

    let error = load_config_for_path(&config_path, ConfigPathSource::Cli)
        .expect_err("reject missing CLI config");

    assert!(error
        .to_string()
        .contains("explicit configuration file does not exist"));
}

#[test]
fn missing_environment_config_is_rejected() {
    let root = TempDirGuard::new("missing-environment");
    let config_path = root.path().join("missing.toml");

    let error = load_config_for_path(&config_path, ConfigPathSource::Environment)
        .expect_err("reject missing environment config");

    assert!(error
        .to_string()
        .contains("explicit configuration file does not exist"));
}

#[test]
fn absent_default_config_uses_builtin_defaults() {
    let _lock = test_env_lock();
    let root = TempDirGuard::new("missing-default");
    let _xdg = EnvGuard::set("XDG_CONFIG_HOME", root.path());
    let config_path = root.path().join("missing.toml");

    let loaded = load_config_for_path(&config_path, ConfigPathSource::Default)
        .expect("load built-in defaults for absent default path");

    assert_eq!(
        loaded.config.panel.width,
        unixnotis_core::Config::default().panel.width
    );
}

#[test]
fn selected_default_is_not_resolved_twice() {
    let _lock = test_env_lock();
    let root = TempDirGuard::new("selected-default");
    let _xdg = EnvGuard::set("XDG_CONFIG_HOME", root.path());
    let path = root.write("selected/config.toml", "[panel]\nwidth = 678");
    let loaded = load_config_for_path(&path, ConfigPathSource::Default).expect("selected config");
    assert_eq!(loaded.config.panel.width, 678);
}
