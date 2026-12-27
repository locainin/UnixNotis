use std::fs;

use super::*;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

#[test]
fn executable_path_accepts_only_regular_executable_files() {
    let path = crate::test_support::unique_temp_path("executable-file");
    fs::write(&path, "#!/bin/sh\nexit 0\n").expect("test executable should be writable");

    #[cfg(unix)]
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
        .expect("test executable permissions should be writable");

    assert!(is_executable_path(&path));

    let _ = fs::remove_file(path);
}

#[test]
fn executable_path_rejects_non_executable_regular_files() {
    let path = crate::test_support::unique_temp_path("plain-file");
    fs::write(&path, "not executable").expect("test file should be writable");

    #[cfg(unix)]
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644))
        .expect("test file permissions should be writable");

    #[cfg(unix)]
    assert!(!is_executable_path(&path));

    let _ = fs::remove_file(path);
}

#[test]
fn executable_path_rejects_directories_and_missing_paths() {
    let dir = crate::test_support::unique_temp_path("dir");
    fs::create_dir(&dir).expect("test directory should be writable");
    let missing = dir.join("missing");

    assert!(!is_executable_path(&dir));
    assert!(!is_executable_path(&missing));

    let _ = fs::remove_dir(dir);
}

#[test]
fn program_lookup_with_explicit_path_uses_executable_rules() {
    let path = crate::test_support::unique_temp_path("explicit-program");
    fs::write(&path, "#!/bin/sh\nexit 0\n").expect("test program should be writable");

    #[cfg(unix)]
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
        .expect("test program permissions should be writable");

    assert!(program_in_path(path.to_string_lossy().as_ref()));

    let _ = fs::remove_file(path);
}

#[test]
fn program_lookup_with_explicit_path_rejects_non_executable_file() {
    let path = crate::test_support::unique_temp_path("explicit-non-executable");
    fs::write(&path, "plain").expect("test program should be writable");

    #[cfg(unix)]
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644))
        .expect("test program permissions should be writable");

    #[cfg(unix)]
    assert!(!program_in_path(path.to_string_lossy().as_ref()));

    let _ = fs::remove_file(path);
}

#[test]
fn program_lookup_follows_path_changes() {
    let _guard = crate::test_support::test_env_lock();
    let root = crate::test_support::unique_temp_path("path-cache");
    let bin_a = root.join("a");
    let bin_b = root.join("b");
    fs::create_dir_all(&bin_a).expect("first bin dir");
    fs::create_dir_all(&bin_b).expect("second bin dir");
    let program = format!("unixnotis-test-tool-{}", std::process::id());
    let first = bin_a.join(&program);
    let second = bin_b.join(&program);
    fs::write(&first, "#!/bin/sh\nexit 0\n").expect("first program");
    fs::write(&second, "#!/bin/sh\nexit 0\n").expect("second program");

    #[cfg(unix)]
    {
        fs::set_permissions(&first, fs::Permissions::from_mode(0o755))
            .expect("first program permissions");
        fs::set_permissions(&second, fs::Permissions::from_mode(0o755))
            .expect("second program permissions");
    }

    let _path = crate::test_support::EnvGuard::set("PATH", bin_a.as_os_str());
    assert!(program_in_path(&program));

    fs::remove_file(&first).expect("remove first program");
    std::env::set_var("PATH", bin_b.to_string_lossy().as_ref());
    assert!(program_in_path(&program));

    std::env::set_var("PATH", root.to_string_lossy().as_ref());
    assert!(!program_in_path(&program));

    let _ = fs::remove_dir_all(root);
}

#[cfg(unix)]
#[test]
fn lookup_accepts_non_utf8_path_entries() {
    use std::os::unix::ffi::OsStrExt;
    let _guard = crate::test_support::test_env_lock();
    let root = crate::test_support::unique_temp_path("native-path");
    let directory = root.join(std::ffi::OsStr::from_bytes(b"bin\xff"));
    fs::create_dir_all(&directory).expect("bin directory");
    let program = directory.join("tool");
    fs::write(&program, "fixture").expect("program");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("permissions");
    let _path = crate::test_support::EnvGuard::set("PATH", &directory);
    let found = program_in_path("tool");
    fs::remove_dir_all(root).expect("cleanup");
    assert!(found);
}

#[test]
fn trusted_lookup_only_accepts_bare_names_in_system_directories() {
    for name in ["", "bin/sh", "/bin/sh"] {
        assert!(trusted_system_program_path(name).is_none(), "{name:?}");
    }
    let shell = trusted_system_program_path("sh").expect("system shell");
    assert!(TRUSTED_SYSTEM_TOOL_DIRS
        .iter()
        .any(|dir| shell == Path::new(dir).join("sh")));
    assert!(is_executable_path(&shell));
}
