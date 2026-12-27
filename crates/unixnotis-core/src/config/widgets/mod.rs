//! Widget config types split by widget family

mod cards;
mod commands;
mod plugin;
mod rows;
mod settings;
mod sliders;
mod stats;
mod toggles;

pub use self::cards::{CardLayout, CardWidgetConfig};
pub use self::plugin::WidgetPluginConfig;
pub use self::rows::{WidgetCell, WidgetTarget};
pub use self::settings::{WidgetDensity, WidgetsConfig};
pub use self::sliders::{NumericParseMode, SliderWidgetConfig};
pub use self::stats::StatWidgetConfig;
pub use self::toggles::{ToggleBackend, ToggleLayout, ToggleWidgetConfig};
