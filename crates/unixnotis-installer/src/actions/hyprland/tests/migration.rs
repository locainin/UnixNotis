use crate::test_support::action::test_context;
use std::fs;
use std::path::PathBuf;

use crate::actions::hyprland::block::{HYPR_BOOTSTRAP_END, HYPR_BOOTSTRAP_START};
use crate::actions::hyprland::{ensure_hyprland_autostart, paths::HyprlandConfigSyntax};
use crate::model::ActionMode;
use crate::paths::InstallPaths;
use crate::service_manager::ServiceManager;
use crate::test_support::env::EnvGuard;

#[test]
fn legacy_managed_bootstrap_is_replaced_in_lua_and_hyprlang_without_touching_manual_lines() {
    let _lock = crate::test_support::env::test_env_lock();

    for (label, file_name, syntax, start, end) in [
        (
            "lua",
            "hyprland.lua",
            HyprlandConfigSyntax::Lua,
            "-- ",
            "-- ",
        ),
        (
            "hyprlang",
            "hyprland.conf",
            HyprlandConfigSyntax::Hyprlang,
            "# ",
            "# ",
        ),
    ] {
        let root = test_root(label);
        let config_home = root.join("config");
        let hypr_dir = config_home.join("hypr");
        fs::create_dir_all(&hypr_dir).expect("Hyprland config directory should be created");
        let config_path = hypr_dir.join(file_name);
        fs::write(&config_path, legacy_config(syntax, start, end))
            .expect("legacy Hyprland config should be written");

        let _config_home = EnvGuard::set("XDG_CONFIG_HOME", &config_home);
        let paths = InstallPaths {
            repo_root: root.join("repo"),
            bin_dir: root.join("local bin"),
            service: ServiceManager::systemd_user(root.join("systemd")),
        };
        let mut ctx = test_context(&paths, ActionMode::Install);

        ensure_hyprland_autostart(&mut ctx);
        let migrated =
            fs::read_to_string(&config_path).expect("migrated config should be readable");
        assert!(migrated.contains(HYPR_BOOTSTRAP_START));
        assert!(migrated.contains(HYPR_BOOTSTRAP_END));
        // A display manager can start Hyprland without the user bin directory on PATH
        assert!(migrated.contains(&format!(
            "'{}'/noticenterctl doctor repair-session --service-manager systemd",
            paths.bin_dir.display()
        )));
        assert!(!migrated.contains("unset-environment"));
        let (manual_before, manual_after) = match syntax {
            HyprlandConfigSyntax::Lua => {
                ("manual_user_startup_before", "manual_user_startup_after")
            }
            HyprlandConfigSyntax::Hyprlang => {
                ("manual-user-startup-before", "manual-user-startup-after")
            }
        };
        assert!(migrated.contains(manual_before));
        assert!(migrated.contains(manual_after));

        // Re-running the migration must not duplicate the managed block or alter manual lines
        ensure_hyprland_autostart(&mut ctx);
        let second = fs::read_to_string(&config_path).expect("config should remain readable");
        assert_eq!(second, migrated);

        fs::remove_dir_all(root).expect("migration fixture should be removed");
    }
}

fn legacy_config(syntax: HyprlandConfigSyntax, start: &str, end: &str) -> String {
    let (manual_before, manual_after, old_lines) = match syntax {
        HyprlandConfigSyntax::Lua => (
            "local manual_user_startup_before = true\n",
            "local manual_user_startup_after = true\n",
            "hl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"systemctl --user unset-environment DBUS_SESSION_BUS_ADDRESS\")\n    hl.exec_cmd(\"dbus-update-activation-environment WAYLAND_DISPLAY\")\nend)\n",
        ),
        HyprlandConfigSyntax::Hyprlang => (
            "exec-once = manual-user-startup-before\n",
            "exec-once = manual-user-startup-after\n",
            "exec-once = systemctl --user unset-environment DBUS_SESSION_BUS_ADDRESS\nexec-once = dbus-update-activation-environment WAYLAND_DISPLAY\n",
        ),
    };
    format!(
        "{manual_before}{start}{HYPR_BOOTSTRAP_START}\n{old_lines}{end}{HYPR_BOOTSTRAP_END}\n{manual_after}"
    )
}

fn test_root(label: &str) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock should be after Unix epoch")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "unixnotis-installer-hyprland-migration-{label}-{}-{stamp}",
        std::process::id()
    ))
}
