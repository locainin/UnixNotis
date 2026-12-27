//! Popup startup, reload, and event-loop module wiring

mod command;
mod reload;
mod runtime;

pub use command::{run, Args};

#[cfg(test)]
mod tests;
