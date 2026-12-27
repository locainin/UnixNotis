//! CSS loading, validation, and hot-reload support shared by `UnixNotis` UIs

// Split CSS responsibilities into focused modules to keep files readable
mod imports;
mod loader;
mod manager;
mod overrides;
mod reload;
mod subscription;
mod watch;

pub use loader::CssLayerSource;
pub use manager::{CssKind, CssLayerReload, CssManager, CssProviderLayer, CssReloadReport};
pub use reload::PendingReload;

use unixnotis_core::DEFAULT_BASE_CSS;

pub const DEFAULT_CSS: &str = DEFAULT_BASE_CSS;
