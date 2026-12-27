//! Shared types and configuration for `UnixNotis`

#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::default_trait_access,
    clippy::format_push_string,
    clippy::needless_continue,
    clippy::option_if_let_else,
    clippy::or_fun_call,
    clippy::ref_option,
    clippy::struct_excessive_bools,
    reason = "reviewed compatibility, wire-format, and bounded numeric conversions that cannot change without breaking public configuration behavior"
)]

pub mod bus_call;
pub mod bus_identity;
pub mod config;
pub mod control;
pub mod css;
pub mod embedded;
pub mod file_watch;
pub mod filesystem;
pub mod model;
pub mod notification_daemons;
pub mod notifications;
pub mod process;
pub mod reconnect;
pub mod service_manager;
#[cfg(test)]
#[path = "tests/support.rs"]
mod test_support;
pub mod time;
pub mod util;

pub use bus_call::*;
pub use bus_identity::*;
pub use config::*;
pub use control::*;
pub use css::*;
pub use embedded::*;
pub use model::*;
pub use notification_daemons::*;
pub use notifications::*;
pub use process::*;
pub use util::program_in_path;
