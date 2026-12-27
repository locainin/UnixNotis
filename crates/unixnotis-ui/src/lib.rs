//! GTK-oriented helpers shared by `UnixNotis` UI binaries
//!
//! # Example
//! ```
//! use unixnotis_ui::css::CssKind;
//!
//! let kind = CssKind::Panel;
//! assert!(matches!(kind, CssKind::Panel));
//! ```

pub mod css;
mod cut_corner;
mod decoration;
pub mod icons;
pub mod presentation;
mod startup;
pub use startup::prepare_ui;

pub use cut_corner::CutCorner;
pub use decoration::NotificationDecoration;
