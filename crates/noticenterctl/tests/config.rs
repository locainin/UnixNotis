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
    assert!(String::from_utf8_lossy(&check.stderr).contains("panel.widht"));
    assert!(run(&["init", "--config", "scratch.toml", "--full"])
        .status
        .success());
    assert!(run(&["check", "--config", "scratch.toml"]).status.success());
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
