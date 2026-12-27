//! Blocking and asynchronous child process construction

#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};

use tokio::process::Command as TokioCommand;
use tracing::warn;
use unixnotis_core::{filesystem::ContainedPath, CommandSpec, Config};

// Missing target used when a command tries to leave the config dir
const BLOCKED_OUTSIDE_ROOT_PROGRAM: &str = ".unixnotis-blocked-command-path";
// Keep warning memory bounded while still suppressing repeat shell-fallback spam
const SHELL_FALLBACK_CACHE_LIMIT: usize = 64;

static COMMAND_CONFIG_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn set_command_config_dir(config_dir: &Path) -> bool {
    // Anchor relative profiles once, before a child changes into the profile directory
    // Keep symlink components intact so the working directory and script use the same alias
    let root = match std::path::absolute(config_dir) {
        Ok(root) => root,
        Err(error) => {
            warn!(%error, "cannot resolve widget command directory");
            return false;
        }
    };
    COMMAND_CONFIG_DIR.get_or_init(|| root.clone()) == &root
}

pub(in crate::ui::widgets::command_runtime) fn spawn_watch_command(
    cmd: &CommandSpec,
) -> std::io::Result<Child> {
    // Only stdout carries watch events, so leave stderr detached
    build_command(cmd, Stdio::null()).spawn()
}

pub(super) fn spawn_capture_command(cmd: &CommandSpec) -> std::io::Result<Child> {
    build_command(cmd, Stdio::piped()).spawn()
}

pub(super) fn spawn_capture_command_async(
    cmd: &CommandSpec,
) -> std::io::Result<tokio::process::Child> {
    TokioCommand::from(build_command(cmd, Stdio::piped())).spawn()
}

fn build_command(cmd: &CommandSpec, stderr: Stdio) -> Command {
    let config_dir = command_config_dir();
    let mut command = match cmd {
        CommandSpec::Direct { program, args, env } => {
            let mut command = Command::new(resolve_direct_program_from_root(
                config_dir.as_deref(),
                program,
            ));
            command.args(args).envs(env);
            command
        }
        CommandSpec::Shell { script } => {
            let _ = log_shell_fallback_once(script);
            let mut command = Command::new("sh");
            // Non-login shell avoids profile sourcing on every widget refresh
            command.arg("-c").arg(script);
            command
        }
    };
    // All execution paths use the same arguments, working directory and process group
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(stderr);
    if let Some(root) = config_dir {
        command.current_dir(root);
    }
    #[cfg(unix)]
    command.process_group(0);
    command
}

fn log_shell_fallback_once(cmd: &str) -> bool {
    let hash = shell_fallback_hash(cmd);
    let cache = shell_fallback_cache();
    let mut cache = match cache.lock() {
        Ok(cache) => cache,
        Err(poisoned) => poisoned.into_inner(),
    };

    if cache.contains(&hash) {
        return false;
    }
    if cache.len() >= SHELL_FALLBACK_CACHE_LIMIT {
        cache.remove(0);
    }
    cache.push(hash);
    drop(cache);

    // Shell-backed commands are expected, but preset review still needs a visible signal
    warn!(
        command = %unixnotis_core::util::log_snippet(cmd),
        command_hash = format_args!("{hash:016x}"),
        "widget command is using shell fallback"
    );
    true
}

fn shell_fallback_cache() -> &'static Mutex<Vec<u64>> {
    static CACHE: OnceLock<Mutex<Vec<u64>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Vec::new()))
}

fn shell_fallback_hash(cmd: &str) -> u64 {
    use std::hash::{Hash, Hasher};

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    cmd.hash(&mut hasher);
    hasher.finish()
}

fn command_config_dir() -> Option<std::borrow::Cow<'static, Path>> {
    use std::borrow::Cow;
    match COMMAND_CONFIG_DIR.get() {
        Some(root) => Some(Cow::Borrowed(root)),
        None => Config::default_config_dir().ok().map(Cow::Owned),
    }
}

fn resolve_direct_program_from_root(config_dir: Option<&Path>, program: &Path) -> PathBuf {
    if !looks_like_relative_path_program(program) {
        return program.to_path_buf();
    }

    // Preset imports rewrite bundled scripts to config-root-relative paths
    if let Some(config_dir) = config_dir {
        let Ok(contained) = ContainedPath::resolve_relative(config_dir, program) else {
            warn!(
                command = %program.display(),
                root = %config_dir.display(),
                "blocked path-like command that escapes the UnixNotis config directory"
            );
            return config_dir.join(BLOCKED_OUTSIDE_ROOT_PROGRAM);
        };
        // Keep the original root so a parent component after a symlink follows filesystem semantics
        return config_dir.join(contained.relative());
    }

    program.to_path_buf()
}

fn looks_like_relative_path_program(program: &Path) -> bool {
    // Bare names still use PATH lookup, while path-like names use the config dir
    !program.is_absolute() && (program == Path::new(".") || program.components().count() > 1)
}

#[cfg(test)]
#[path = "tests/builder.rs"]
mod tests;
