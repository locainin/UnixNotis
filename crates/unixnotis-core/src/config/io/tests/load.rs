//! Tests for bounded configuration loading and parsing

use std::fs;
use std::io::Cursor;

use crate::{CommandSpec, Config, ConfigError, MAX_CONFIG_BYTES};

use super::super::load::read_config_contents;
use super::support::{env_lock, test_root, EnvGuard};

const EXPECTED_MAX_CONFIG_BYTES: usize = 1_048_576;

#[test]
fn load_from_path_reads_toml_and_applies_runtime_defaults() {
    let root = test_root("load-from-path");
    // Start from a clean root so the test only sees the TOML written below
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("config dir");
    let path = root.join("config.toml");
    // Deliberately use too-small refresh intervals to prove load sanitization still runs
    fs::write(
        &path,
        r#"
        [panel]
        title = "Loaded Title"

        [widgets]
        refresh_interval_ms = 1
        refresh_interval_slow_ms = 50
        "#,
    )
    .expect("config file");

    let config = Config::load_from_path(&path).expect("config should load");

    // User text should survive loading while runtime defaults repair unsafe timing values
    assert_eq!(config.panel.title, "Loaded Title");
    assert_eq!(config.widgets.refresh_interval_ms, 100);
    assert_eq!(config.widgets.refresh_interval_slow_ms, 100);

    let _ = fs::remove_dir_all(root);
}

#[test]
fn load_from_path_returns_parse_error_for_invalid_toml() {
    let root = test_root("load-invalid");
    // Parse failures should come from the target file, not from leftover temp data
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("config dir");
    let path = root.join("config.toml");
    fs::write(&path, "[panel\n").expect("invalid config");

    let err = Config::load_from_path(&path).expect_err("invalid toml should fail");

    assert!(matches!(err, ConfigError::ParseFailed(_)));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn parse_returns_the_config_produced_by_the_report_pipeline() {
    let config = Config::parse(
        r#"
        [panel]
        title = "Parsed Title"
        "#,
    )
    .expect("valid config text should parse");

    assert_eq!(config.panel.title, "Parsed Title");
}

#[test]
fn default_history_keeps_active_budget_without_archived_retention() {
    let config = Config::default();

    assert_eq!(config.history.max_entries, 0);
    assert_eq!(config.history.max_active, 12);
    assert!(!config.history.transient_to_history);
}

#[test]
fn explicit_history_limit_remains_opt_in() {
    let config =
        Config::parse("[history]\nmax_entries = 7\n").expect("explicit history limit should parse");

    assert_eq!(config.history.max_entries, 7);
}

#[test]
fn partial_brightness_uses_brightness_defaults_for_omitted_fields() {
    let config = Config::parse(
        r#"
        [widgets.brightness]
        enabled = false
        label = "Panel Brightness"
        min = 10.0
        max = 85.0
        "#,
    )
    .expect("partial brightness config should parse");

    assert!(!config.widgets.brightness.enabled);
    assert_eq!(config.widgets.brightness.label, "Panel Brightness");
    assert_eq!(config.widgets.brightness.min.to_bits(), 10.0_f64.to_bits());
    assert_eq!(config.widgets.brightness.max.to_bits(), 85.0_f64.to_bits());
    assert_eq!(
        config.widgets.brightness.icon,
        "display-brightness-symbolic"
    );
    assert_eq!(config.widgets.brightness.icon_muted, None);
    assert_eq!(
        config.widgets.brightness.get_cmd,
        CommandSpec::direct("brightnessctl", ["-m"])
    );
    assert_eq!(
        config.widgets.brightness.set_cmd,
        CommandSpec::direct("brightnessctl", ["s", "{value}%"])
    );
    assert_eq!(config.widgets.brightness.toggle_cmd, None);
}

#[test]
fn partial_brightness_preserves_explicit_custom_commands() {
    let config = Config::parse(
        r#"
        [widgets.brightness]
        get_cmd = { mode = "direct", program = "custom-brightness", args = ["get"] }
        set_cmd = { mode = "direct", program = "custom-brightness", args = ["set", "{value}"] }
        toggle_cmd = { mode = "direct", program = "custom-brightness", args = ["toggle"] }
        "#,
    )
    .expect("custom brightness commands should parse");

    assert_eq!(
        config.widgets.brightness.get_cmd,
        CommandSpec::direct("custom-brightness", ["get"])
    );
    assert_eq!(
        config.widgets.brightness.set_cmd,
        CommandSpec::direct("custom-brightness", ["set", "{value}"])
    );
    assert_eq!(
        config.widgets.brightness.toggle_cmd,
        Some(CommandSpec::direct("custom-brightness", ["toggle"]))
    );
    assert_eq!(
        config.widgets.brightness.icon,
        "display-brightness-symbolic"
    );
    assert_eq!(config.widgets.brightness.icon_muted, None);
}

#[test]
fn omitted_brightness_section_uses_the_brightness_profile() {
    let config = Config::parse("[widgets]\ntoggle_columns = 3\n")
        .expect("widgets config without brightness should parse");

    assert_eq!(
        config.widgets.brightness,
        Config::default().widgets.brightness
    );
}

#[test]
fn partial_brightness_keeps_unknown_key_diagnostics() {
    let report = Config::parse_with_report(
        r#"
        [widgets.brightness]
        label = "Panel Brightness"
        unknown_brightness_key = true
        "#,
    )
    .expect("unknown brightness keys should not reject the config");

    assert!(report.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "config.unknown-key"
            && diagnostic.path.as_deref() == Some("widgets.brightness.unknown_brightness_key")
    }));
}

#[test]
fn partial_brightness_rejects_invalid_known_field_types() {
    let error = Config::parse(
        r#"
        [widgets.brightness]
        min = "not-a-number"
        "#,
    )
    .expect_err("invalid brightness field types should reject the config");

    assert!(matches!(error, ConfigError::ParseFailed(_)));
}

#[test]
fn obsolete_theme_mode_is_reported_and_default_rendering_omits_it() {
    let report = Config::parse_with_report(
        r#"
        [theme]
        mode = "stock"
        popup_css = "popup.css"
        "#,
    )
    .expect("obsolete theme mode should be ignored");

    assert_eq!(report.config.theme.popup_css, "popup.css");
    assert!(report.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "config.unknown-key" && diagnostic.path.as_deref() == Some("theme.mode")
    }));
    let rendered = toml::to_string_pretty(&Config::default()).expect("default config renders");
    assert!(!rendered.contains("mode = \"stock\""));
    assert!(!rendered.contains("mode = \"custom\""));
}

#[test]
fn sound_file_hints_require_explicit_configuration() {
    let defaults = Config::parse("").expect("default current config should parse");
    let enabled = Config::parse(
        r#"
        [sound]
        allow_file_hints = true
        allowed_file_hint_dirs = ["sounds", "/srv/notification-sounds"]
        "#,
    )
    .expect("sound hint policy should parse");

    assert!(!defaults.sound.allow_file_hints);
    assert!(defaults.sound.allowed_file_hint_dirs.is_empty());
    assert!(enabled.sound.allow_file_hints);
    assert_eq!(
        enabled.sound.allowed_file_hint_dirs,
        ["sounds", "/srv/notification-sounds"]
    );
}

#[test]
fn load_from_path_rejects_oversized_config_before_parsing() {
    assert_eq!(MAX_CONFIG_BYTES, EXPECTED_MAX_CONFIG_BYTES as u64);
    let root = test_root("load-oversized");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("config dir");
    let path = root.join("config.toml");
    let file = fs::File::create(&path).expect("oversized config file");
    // A sparse file exercises the metadata guard without allocating the payload in the test
    file.set_len(EXPECTED_MAX_CONFIG_BYTES as u64 + 1)
        .expect("oversized config length");

    let error = Config::load_from_path(&path).expect_err("oversized config should fail");

    assert!(matches!(
        error,
        ConfigError::TooLarge {
            size,
            max,
        } if size == EXPECTED_MAX_CONFIG_BYTES as u64 + 1
            && max == EXPECTED_MAX_CONFIG_BYTES as u64
    ));
    assert_eq!(
        error.shareable_summary(),
        "Configuration file exceeds the maximum supported size"
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn bounded_reader_accepts_exact_limit_and_rejects_a_growing_stream() {
    assert_eq!(MAX_CONFIG_BYTES, EXPECTED_MAX_CONFIG_BYTES as u64);
    let declared_oversized = read_config_contents(
        Cursor::new(Vec::<u8>::new()),
        EXPECTED_MAX_CONFIG_BYTES as u64 + 1,
    )
    .expect_err("declared oversized input should fail before reading");

    assert!(matches!(
        declared_oversized,
        ConfigError::TooLarge { size, max }
            if size == EXPECTED_MAX_CONFIG_BYTES as u64 + 1
                && max == EXPECTED_MAX_CONFIG_BYTES as u64
    ));

    let exact = vec![b' '; EXPECTED_MAX_CONFIG_BYTES];

    let contents = read_config_contents(Cursor::new(exact), EXPECTED_MAX_CONFIG_BYTES as u64)
        .expect("a config at the exact size limit should be accepted");

    assert_eq!(contents.len(), EXPECTED_MAX_CONFIG_BYTES);

    let grew_after_metadata = vec![b' '; EXPECTED_MAX_CONFIG_BYTES + 1];
    let error = read_config_contents(Cursor::new(grew_after_metadata), 0)
        .expect_err("a stream that grows beyond the limit should be rejected");

    assert!(matches!(
        error,
        ConfigError::TooLarge { size, max }
            if size == EXPECTED_MAX_CONFIG_BYTES as u64 + 1
                && max == EXPECTED_MAX_CONFIG_BYTES as u64
    ));
}

#[test]
fn shareable_error_summaries_never_echo_private_error_details() {
    let error = ConfigError::ParseFailed("secret_command = 'private-parser-sentinel'".to_string());

    let summary = error.shareable_summary();

    assert_eq!(summary, "Configuration TOML or schema is invalid");
    assert!(!summary.contains("secret_command"));
    assert!(!summary.contains("private-parser-sentinel"));
}

#[test]
fn load_default_reads_config_when_default_file_exists() {
    let _guard = env_lock();
    let root = test_root("load-default-existing");
    // Default-path discovery reads process-global env, so this test owns the env lock
    let _ = fs::remove_dir_all(&root);
    let config_dir = root.join("unixnotis");
    fs::create_dir_all(&config_dir).expect("config dir");
    fs::write(
        config_dir.join("config.toml"),
        r#"
        [panel]
        title = "Default Path Title"
        "#,
    )
    .expect("default config file");

    let _xdg = EnvGuard::set("XDG_CONFIG_HOME", root.as_os_str());
    let _home = EnvGuard::set("HOME", root.as_os_str());
    // This exercises the public default loader instead of the explicit-path helper
    let startup = Config::load_for_startup(None).expect("default config should load");
    assert_eq!(startup.source, crate::ConfigOrigin::Default);
    let config = startup.report.config;

    assert_eq!(config.panel.title, "Default Path Title");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn load_default_returns_sanitized_stock_config_when_file_is_missing() {
    let _guard = env_lock();
    let root = test_root("load-default-missing");
    // Missing config should not require creating the config directory first
    let _ = fs::remove_dir_all(&root);

    let _xdg = EnvGuard::set("XDG_CONFIG_HOME", root.as_os_str());
    let _home = EnvGuard::set("HOME", root.as_os_str());
    let startup = Config::load_for_startup(None).expect("missing config should fall back");
    assert_eq!(startup.source, crate::ConfigOrigin::Builtin);
    assert!(Config::load_for_startup(Some(startup.path)).is_err());
    let config = startup.report.config;

    // Fallback config still passes through the runtime sanitizer
    assert_eq!(config.panel.title, crate::PanelConfig::default().title);
    assert_eq!(config.widgets.refresh_interval_ms, 1000);

    let _ = fs::remove_dir_all(root);
}

#[test]
fn partial_config_keeps_section_defaults() {
    let defaults = Config::default();
    let config = Config::parse("[panel.margin]\nleft = 30\n[popups.margin]\ntop = 40\n")
        .expect("partial layout");
    assert_eq!(
        config.panel.margin,
        crate::Margins {
            left: 30,
            ..defaults.panel.margin
        }
    );
    assert_eq!(
        config.popups.margin,
        crate::Margins {
            top: 40,
            ..defaults.popups.margin
        }
    );
}

#[test]
fn empty_config_uses_defaults_without_a_marker() {
    let config = Config::parse("").expect("empty file");
    assert_eq!(config.panel.width, Config::default().panel.width);
    let rendered = crate::render_default_config_toml(&config).expect("render configuration");
    assert!(!rendered.contains("config_version"));
}

#[test]
fn unknown_fields_never_select_a_different_schema() {
    let report = Config::parse_with_report(
        "config_version = 99\n[theme]\nstyle_css = 'other.css'\n[media]\nwhitelist = ['old']\n",
    )
    .expect("unknown fields");
    assert_eq!(report.config.theme.base_css, "base.css");
    assert!(report.config.media.allowlist.is_empty());
    for key in ["config_version", "theme.style_css", "media.whitelist"] {
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.path.as_deref() == Some(key)),
            "missing {key}"
        );
    }
}

#[test]
fn default_config_rejects_unusable_parent() {
    let _guard = env_lock();
    let root = test_root("default-unusable");
    fs::create_dir_all(&root).expect("create config root");
    fs::write(root.join("unixnotis"), "file").expect("invalid parent");
    let _xdg = EnvGuard::set("XDG_CONFIG_HOME", root.as_os_str());
    assert!(matches!(
        Config::load_for_startup(None),
        Err(ConfigError::ReadFailed(_))
    ));
    fs::remove_dir_all(root).expect("clean up");
}

#[test]
fn broken_default_link_does_not_select_builtin_settings() {
    let guard = env_lock();
    let root = test_root("dangling-default");
    let directory = root.join("unixnotis");
    fs::create_dir_all(&directory).expect("config directory");
    std::os::unix::fs::symlink("missing", directory.join("config.toml")).expect("config link");
    let xdg = EnvGuard::set("XDG_CONFIG_HOME", root.as_os_str());
    let result = Config::load_for_startup(None);
    fs::remove_dir_all(root).expect("clean up");
    drop(xdg);
    drop(guard);
    assert!(matches!(result, Err(ConfigError::ReadFailed(_))));
}

#[test]
fn preset_text_obeys_the_runtime_file_limit() {
    let mut text = " ".repeat(EXPECTED_MAX_CONFIG_BYTES);
    Config::parse(&text).expect("exact limit");
    text.push(' ');
    assert!(matches!(
        Config::parse(&text),
        Err(ConfigError::TooLarge { .. })
    ));
}

#[test]
fn partial_panel_actions_keep_role_defaults() {
    let config = Config::parse(
        "[panel.search_action]\ntooltip = 'Find'\n[panel.close_action]\nicon_only = false\n",
    )
    .expect("partial actions");
    assert_eq!(config.panel.search_action.tooltip, "Find");
    assert!(config.panel.search_action.icon_only);
    assert!(!config.panel.close_action.icon_only);
    assert_eq!(config.panel.close_action.label, "Close");
}

#[test]
fn linked_config_requires_a_regular_target() {
    let root = test_root("linked-config");
    fs::create_dir_all(&root).expect("config directory");
    let path = root.join("config.toml");
    let target = root.join("profile.toml");
    fs::write(&target, "[panel]\nwidth = 517").expect("write profile");
    std::os::unix::fs::symlink(&target, &path).expect("link to config");
    assert_eq!(
        Config::load_from_path(&path)
            .expect("linked profile")
            .panel
            .width,
        517
    );

    fs::remove_file(&target).expect("remove profile");
    std::os::unix::fs::symlink("/dev/null", &target).expect("link to device");
    let result = Config::load_from_path(&path);
    fs::remove_dir_all(root).expect("clean up");
    assert!(matches!(result, Err(ConfigError::ReadFailed(_))));
}
