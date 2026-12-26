//! Trusted external tool lookup for daemon operational helpers

#[expect(
    clippy::cfg_not_test,
    reason = "tests route helper commands through temporary tool directories"
)]
#[cfg(not(test))]
mod routing {
    pub use unixnotis_core::util::trusted_system_program_path;
}
#[cfg(test)]
#[path = "tests/routing.rs"]
pub mod routing;
use routing::trusted_system_program_path as trusted_program_path;

use std::path::PathBuf;
use std::process::Command;
use tokio::process::Command as TokioCommand;

pub fn command(program: &str) -> std::io::Result<Command> {
    // Resolve first so std::process never searches inherited PATH
    Ok(Command::new(program_path(program)?))
}

pub fn tokio_command(program: &str) -> std::io::Result<TokioCommand> {
    // Tokio receives the same resolved path as synchronous process launches
    command(program).map(Into::into)
}

pub fn program_path(program: &str) -> std::io::Result<PathBuf> {
    // Missing trusted tools are reported before any process state is created
    trusted_program_path(program).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{program} not found in trusted system tool directories"),
        )
    })
}

#[cfg(test)]
mod tests;
