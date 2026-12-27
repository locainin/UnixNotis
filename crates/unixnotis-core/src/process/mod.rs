//! Typed child-process descriptions shared across `UnixNotis` binaries

mod spec;

pub use spec::CommandSpec;

#[cfg(test)]
mod tests;
