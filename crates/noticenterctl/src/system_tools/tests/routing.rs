use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

pub fn trusted_system_program_path(program: &str) -> Option<PathBuf> {
    if program.is_empty() || program.contains(std::path::MAIN_SEPARATOR) {
        return None;
    }
    // Resolve against one snapshot even if the fixture is dropped during lookup
    let Some(bin) = lock_fake_tool_bin().clone() else {
        return unixnotis_core::util::trusted_system_program_path(program);
    };
    let candidate = bin.join(program);
    executable_file(&candidate).then_some(candidate)
}

fn executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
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
    // Recovering a poisoned fixture lock preserves isolation after another test unwinds
    let lock = TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut fake_bin = lock_fake_tool_bin();
    let previous = fake_bin.replace(path.to_path_buf());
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
