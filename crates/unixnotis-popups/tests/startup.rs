//! Check the complete command-line handoff without connecting to a desktop

use std::process::Command;

#[test]
fn explicit_config_reaches_gtk_display_setup() {
    let home = tempfile::tempdir().expect("isolated home");
    let config = home.path().join("custom.toml");
    std::fs::write(&config, "[popups]\nwidth = 380\n").expect("write config");

    // An absent display stops startup immediately after GTK parses its arguments
    let output = Command::new(env!("CARGO_BIN_EXE_unixnotis-popups"))
        .env_clear()
        .env("HOME", home.path())
        .env("XDG_SESSION_TYPE", "wayland")
        .env("GDK_BACKEND", "x11")
        .arg("--config")
        .arg(config)
        .output()
        .expect("start popups");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("open display"), "{stderr}");
    assert!(!output.status.success());
}
