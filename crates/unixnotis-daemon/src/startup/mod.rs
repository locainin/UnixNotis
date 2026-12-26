//! Tracing and display readiness for daemon startup

mod tracing;
mod wayland;

pub use tracing::init_tracing;
pub use wayland::ensure_wayland_session;

#[cfg(test)]
mod tests;
