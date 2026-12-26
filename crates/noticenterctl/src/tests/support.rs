//! Shared process-environment guards for CLI tests

use std::ffi::{OsStr, OsString};
use std::sync::{Mutex, MutexGuard, OnceLock};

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
