//! Executable discovery with trusted-path support

use std::env;
use std::path::{Path, PathBuf};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

pub const TRUSTED_SYSTEM_TOOL_DIRS: [&str; 4] = ["/usr/bin", "/bin", "/usr/sbin", "/sbin"];

/// Check the current filesystem each time a config or setup probe selects a backend
#[must_use]
pub fn program_in_path(program: &str) -> bool {
    if program.contains(std::path::MAIN_SEPARATOR) {
        return is_executable_path(Path::new(program));
    }
    // Tools can be installed or removed while PATH itself stays unchanged
    env::var_os("PATH").is_some_and(|paths| {
        env::split_paths(&paths).any(|dir| is_executable_path(&dir.join(program)))
    })
}

#[must_use]
pub fn trusted_system_program_path(program: &str) -> Option<PathBuf> {
    if program.is_empty() || program.contains(std::path::MAIN_SEPARATOR) {
        return None;
    }

    // Security-sensitive helpers use an explicit FHS policy instead of attacker-controlled PATH
    TRUSTED_SYSTEM_TOOL_DIRS
        .iter()
        .map(|directory| Path::new(directory).join(program))
        .find(|path| is_executable_path(path))
}

fn is_executable_path(path: &Path) -> bool {
    // Backend selection only succeeds when the target is a regular executable
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

#[cfg(test)]
#[path = "tests/programs.rs"]
mod tests;
