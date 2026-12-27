use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

pub(super) fn trusted_system_program_path(program: &str) -> Option<PathBuf> {
    if program.is_empty() || program.contains(std::path::MAIN_SEPARATOR) {
        return None;
    }
    // Unit tests never resolve or launch tools installed on the host
    fake_program_path(program)
}

fn executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

fn fake_program_path(program: &str) -> Option<PathBuf> {
    let fake_bin = lock_fake_tool_bin();
    let candidate = fake_bin.as_ref()?.join(program);
    executable_file(&candidate).then_some(candidate)
}

pub struct FakeToolBinGuard {
    _lock: MutexGuard<'static, ()>,
    previous: Option<PathBuf>,
}

impl Drop for FakeToolBinGuard {
    fn drop(&mut self) {
        *lock_fake_tool_bin() = self.previous.take();
    }
}

pub fn use_fake_tool_bin(path: &Path) -> FakeToolBinGuard {
    let lock = TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut fake_bin = lock_fake_tool_bin();
    let previous = fake_bin.replace(path.to_path_buf());
    drop(fake_bin);
    FakeToolBinGuard {
        _lock: lock,
        previous,
    }
}

// Async tests may resume on another worker, so fake paths are process-wide
static TEST_LOCK: Mutex<()> = Mutex::new(());
static FAKE_BIN: Mutex<Option<PathBuf>> = Mutex::new(None);

fn lock_fake_tool_bin() -> MutexGuard<'static, Option<PathBuf>> {
    FAKE_BIN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
