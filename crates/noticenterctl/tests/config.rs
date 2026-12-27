//! Exercise local commands through the real parser without a desktop session

use std::fs;
use std::process::Command;
use unixnotis_core::{Config, ConfigDiagnosticKind};

fn config_command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_noticenterctl"));
    command
        .env_remove("UNIXNOTIS_CONFIG_PATH")
        .env("DBUS_SESSION_BUS_ADDRESS", "invalid:")
        .arg("config");
    command
}

#[test]
fn examples_match_runtime_defaults() {
    let defaults = Config::parse("").expect("empty config");
    for options in [vec!["example"], vec!["example", "--full"]] {
        let output = config_command().args(&options).output().expect("example");
        assert!(output.status.success(), "{:?}", output.stderr);
        let text = String::from_utf8(output.stdout).expect("TOML");
        assert!(!text.contains("config_version"));
        assert!(text.contains("noticenterctl config check"));
        assert_eq!(text.contains("[widgets.volume]"), options.len() == 2);
        let report = Config::parse_with_report(&text).expect("load example");
        assert!(
            !report
                .diagnostics
                .iter()
                .any(|d| d.kind == ConfigDiagnosticKind::Warning),
            "{:?}",
            report.diagnostics
        );
        assert_eq!(
            toml::Value::try_from(report.config).expect("example values"),
            toml::Value::try_from(&defaults).expect("defaults")
        );
    }
}

#[test]
fn init_preserves_existing_files_and_check_explains_mistakes() {
    let root = std::env::temp_dir().join(format!("unixnotis-config-cli-{}", std::process::id()));
    fs::create_dir(&root).expect("exclusive directory");
    let run = |args: &[&str]| {
        config_command()
            .env("XDG_CONFIG_HOME", &root)
            .current_dir(&root)
            .args(args)
            .output()
            .expect("local command")
    };
    let config = root.join("unixnotis/config.toml");
    assert!(!run(&["check"]).status.success());
    assert!(!config.exists());
    let init = run(&["init"]);
    assert!(
        init.status.success(),
        "{}",
        String::from_utf8_lossy(&init.stderr)
    );
    assert!(run(&["check"]).status.success());
    let typo = "[panel]\nwidht = 390\n";
    fs::write(&config, typo).expect("edit");
    assert!(!run(&["init", "--full"]).status.success());
    assert_eq!(fs::read_to_string(&config).expect("read"), typo);
    let check = run(&["check"]);
    assert!(!check.status.success());
    let message = String::from_utf8_lossy(&check.stderr);
    assert!(
        message.contains("panel.widht") && message.contains("panel.width"),
        "{message}"
    );
    assert!(run(&["init", "--config", "scratch.toml", "--full"])
        .status
        .success());
    assert!(run(&["check", "--config", "scratch.toml"]).status.success());
    assert!(!root.join("base.css").exists() && !root.join("scripts").exists());
    fs::write(&config, "[panel]\nwidth = 'wide'").expect("wrong type");
    let check = run(&["check"]);
    assert!(!check.status.success());
    assert!(
        String::from_utf8_lossy(&check.stderr).contains("panel.width"),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    fs::write(&config, "[history]\nmax_entries = 999999").expect("large number");
    let check = run(&["check"]);
    assert!(check.status.success());
    assert!(String::from_utf8_lossy(&check.stderr).contains("5000"));
    fs::remove_dir_all(root).expect("clean up");
}

#[test]
fn css_check_reports_ignored_keys_and_all_missing_layers() {
    let root = std::env::temp_dir().join(format!("unixnotis-css-config-{}", std::process::id()));
    fs::create_dir(&root).expect("exclusive directory");
    let path = root.join("config.toml");
    fs::write(&path, "[panel]\nwidht = 400\n").expect("write config");
    let output = Command::new(env!("CARGO_BIN_EXE_noticenterctl"))
        .args(["css-check", "--config"])
        .arg(&path)
        .env("DBUS_SESSION_BUS_ADDRESS", "invalid:")
        .output()
        .expect("css-check");
    fs::remove_dir_all(root).expect("remove fixture");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr.matches("panel.widht").count(), 1, "{stderr}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("errors: 5"), "{stdout}");
    assert!(stdout.contains("warnings: 0"), "{stdout}");
}

#[test]
fn initialized_profile_exports_a_complete_theme_without_overwriting_edits() {
    let root = std::env::temp_dir().join(format!("unixnotis-init-profile-{}", std::process::id()));
    fs::create_dir(&root).expect("exclusive root");
    let dir = root.join("unixnotis");
    fs::create_dir(&dir).expect("create profile");
    fs::write(dir.join("base.css"), "/* user palette */").expect("write user stylesheet");
    let init = config_command()
        .env("XDG_CONFIG_HOME", &root)
        .arg("init")
        .output()
        .expect("initialize config");
    let bundle = root.join("new.unixnotis");
    let export = Command::new(env!("CARGO_BIN_EXE_noticenterctl"))
        .env("XDG_CONFIG_HOME", &root)
        .args(["preset", "export"])
        .arg(&bundle)
        .output()
        .expect("export preset");
    let palette = fs::read_to_string(dir.join("base.css")).expect("read retained stylesheet");
    let inspect = Command::new(env!("CARGO_BIN_EXE_noticenterctl"))
        .args(["preset", "inspect"])
        .arg(bundle)
        .output()
        .expect("inspect preset");
    fs::remove_dir_all(root).expect("remove profile");
    assert!(init.status.success(), "{init:?}");
    assert!(export.status.success(), "{export:?}");
    assert_eq!(palette, "/* user palette */");
    let files = String::from_utf8(inspect.stdout).expect("decode listing");
    for path in [
        "base.css",
        "panel.css",
        "widgets.css",
        "popup.css",
        "media.css",
        "scripts/unixnotis-blue-light-lib",
    ] {
        assert!(
            files.contains(&format!("  - {path}\n")),
            "missing {path}: {files}"
        );
    }
}

#[test]
fn import_checks_missing_theme_before_changing_the_profile() {
    let root = std::env::temp_dir().join(format!("unixnotis-overlay-{}", std::process::id()));
    fs::create_dir(&root).expect("create test root");
    let source = root.join("source/unixnotis");
    let target = root.join("target/unixnotis");
    fs::create_dir_all(&source).expect("create source");
    fs::create_dir_all(&target).expect("create destination");
    fs::write(source.join("config.toml"), "[panel]\nwidth = 540\n").expect("write source");
    fs::write(target.join("config.toml"), "[panel]\nwidth = 370\n").expect("write destination");
    let bundle = root.join("overlay.unixnotis");
    let preset = |dir: &str, action: &str, flags: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_noticenterctl"))
            .env("XDG_CONFIG_HOME", root.join(dir))
            .args(["preset", action])
            .arg(&bundle)
            .args(flags)
            .output()
            .expect("run preset command")
    };
    assert!(preset("source", "export", &[]).status.success());
    let missing = preset(
        "missing",
        "import",
        &["--dry-run", "--except", "config.toml"],
    );
    assert!(!missing.status.success());
    assert!(
        !root.join("missing").exists(),
        "dry-run must not create the profile"
    );
    for flags in [&["--dry-run"][..], &[]] {
        let output = preset("target", "import", flags);
        assert!(!output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("base.css"));
        assert_eq!(
            fs::read_to_string(target.join("config.toml")).expect("read existing config"),
            "[panel]\nwidth = 370\n"
        );
        assert_eq!(fs::read_dir(&target).expect("list destination").count(), 1);
    }
    for file in [
        "base.css",
        "panel.css",
        "popup.css",
        "widgets.css",
        "media.css",
    ] {
        fs::write(target.join(file), "/* kept */").expect("write local stylesheet");
    }
    assert!(preset("target", "import", &["--dry-run"]).status.success());
    fs::remove_dir_all(root).expect("clean up");
}
