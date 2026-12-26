mod config_root;
mod inspect;
mod manifest;
mod pathing;

use super::config_root::PresetFileSource;
use crate::test_support::TempDirGuard;
use std::fs;
use std::path::PathBuf;

// Path-only checks never touch the filesystem and need no temporary directory
pub(super) fn lexical_root(name: &str) -> PathBuf {
    PathBuf::from("/config/unixnotis").join(name)
}

pub(super) fn make_source(
    root: &TempDirGuard,
    relative_path: &str,
    contents: &[u8],
) -> PresetFileSource {
    let source_path = root.write(relative_path, contents);
    let metadata = fs::metadata(&source_path).expect("metadata");
    #[cfg(unix)]
    let mode = {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o777
    };
    #[cfg(not(unix))]
    let mode = 0o644;

    PresetFileSource {
        relative_path: PathBuf::from(relative_path),
        source_path,
        size: metadata.len(),
        mode,
        source_contents: contents.to_vec(),
        contents_override: None,
    }
}
