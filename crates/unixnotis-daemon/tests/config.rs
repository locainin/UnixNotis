//! The check command runs before the daemon connects to Wayland or D-Bus

use std::fs;
use std::process::Command;

#[test]
fn check_logs_ignored_keys_after_tracing_starts() {
    let path = std::env::temp_dir().join(format!("unixnotis-check-{}.toml", std::process::id()));
    unixnotis_core::filesystem::write_file_if_missing(&path, b"[panel]\nwidht = 400", 0o600)
        .map(|created| assert!(created))
        .expect("create config");
    let output = Command::new(env!("CARGO_BIN_EXE_unixnotis-daemon"))
        .env("RUST_LOG", "warn")
        .args(["--check", "--config"])
        .arg(&path)
        .output()
        .expect("check");
    fs::remove_file(path).expect("clean up");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("panel.widht"));
}
