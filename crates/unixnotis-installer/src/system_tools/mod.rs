//! Trusted external tool lookup for installer probes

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

mod process;
pub use process::{output_bounded, BoundedOutput};

use std::path::PathBuf;
use std::process::Command;

pub fn command(program: &str) -> std::io::Result<Command> {
    // Resolve before construction so installer probes cannot inherit a hostile PATH entry
    Ok(Command::new(program_path(program)?))
}

pub fn program_path(program: &str) -> std::io::Result<PathBuf> {
    // Callers receive one consistent missing-tool error without starting a child
    trusted_program_path(program).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{program} not found in trusted system tool directories"),
        )
    })
}

pub fn program_exists(program: &str) -> bool {
    // Availability uses the same policy as actual command construction
    trusted_program_path(program).is_some()
}

#[cfg(test)]
mod tests;
