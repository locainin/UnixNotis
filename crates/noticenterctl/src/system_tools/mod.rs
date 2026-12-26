//! Trusted external tool lookup for local diagnostic helpers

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
pub use routing::trusted_system_program_path as trusted_program_path;

use std::process::Command;
use unixnotis_core::CommandSpec;

pub fn command(program: &str) -> std::io::Result<Command> {
    let path = trusted_program_path(program).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{program} not found in trusted system tool directories"),
        )
    })?;
    Ok(Command::new(path))
}

pub fn command_from_spec(spec: &CommandSpec) -> std::io::Result<Command> {
    let CommandSpec::Direct { program, args, env } = spec else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "trusted system tool commands must use direct mode",
        ));
    };
    let name = program.to_str().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "trusted system tool program is not UTF-8",
        )
    })?;
    let mut child = command(name)?;
    child.args(args).envs(env);
    Ok(child)
}

pub fn tokio_command_from_spec(spec: &CommandSpec) -> std::io::Result<tokio::process::Command> {
    // Conversion preserves the trusted executable, literal arguments and child environment
    command_from_spec(spec).map(Into::into)
}

#[cfg(test)]
mod tests;
