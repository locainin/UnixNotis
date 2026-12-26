//! Configuration filesystem operations

mod error;
mod load;
mod paths;
mod scripts;

pub use error::ConfigError;
pub use load::{ConfigOrigin, StartupConfig, MAX_CONFIG_BYTES};
pub use paths::ThemePaths;

#[cfg(test)]
mod tests;
