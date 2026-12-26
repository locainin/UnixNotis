//! Shared environment and temporary directory guards for CLI tests

use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use unixnotis_core::CommandSpec;

// Build direct argv fixtures for the environment and path validation tables
pub fn direct_command(command: &str) -> CommandSpec {
    let words = shell_words::split(command).expect("valid fixture quoting");
    let mut words = words.iter().peekable();
    let mut env = Vec::new();
    while let Some((key, value)) = words
        .peek()
        .and_then(|word| word.split_once('='))
        .filter(|(key, _)| !key.contains('/'))
    {
        env.push((key, value));
        words.next();
    }
    let mut spec = CommandSpec::direct(words.next().expect("fixture program"), words);
    for (key, value) in env {
        spec = spec.with_env(key, value);
    }
    spec
}

pub fn test_env_lock() -> MutexGuard<'static, ()> {
    // Every test that mutates process environment must share this one lock
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub struct EnvGuard {
    name: &'static str,
    previous: Option<OsString>,
}

impl EnvGuard {
    pub fn set(name: &'static str, value: impl AsRef<OsStr>) -> Self {
        let previous = std::env::var_os(name);
        std::env::set_var(name, value);
        Self { name, previous }
    }

    pub fn remove(name: &'static str) -> Self {
        let previous = std::env::var_os(name);
        std::env::remove_var(name);
        Self { name, previous }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        // Restoring in Drop isolates later tests even when an assertion unwinds
        match self.previous.take() {
            Some(value) => std::env::set_var(self.name, value),
            None => std::env::remove_var(self.name),
        }
    }
}

// Each fixture owns a fresh directory, even when test processes run concurrently
pub struct TempDirGuard {
    pub path: PathBuf,
}

impl TempDirGuard {
    pub fn new(name: &str) -> Self {
        static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "unixnotis-{name}-{}-{stamp}-{serial}",
            std::process::id()
        ));
        // Refuse to reuse an existing directory because Drop removes its entire tree
        fs::create_dir(&path).expect("create test directory");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn create_dir(&self, relative: impl AsRef<Path>) -> PathBuf {
        let path = self.path.join(relative);
        fs::create_dir_all(&path).expect("create fixture directory");
        path
    }

    pub fn write_executable(&self, name: &str, contents: &str) {
        let path = self.write(name, contents);
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("mark executable");
    }

    pub fn write(&self, relative_path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> PathBuf {
        let path = self.path.join(relative_path);
        fs::create_dir_all(path.parent().expect("fixture parent"))
            .expect("create fixture directories");
        fs::write(&path, contents).expect("write fixture");
        path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        // Preserve the original assertion failure during unwinding
        let _ = fs::remove_dir_all(&self.path);
    }
}
