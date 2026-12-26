use serde::{Deserialize, Serialize};

use crate::CommandSpec;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
// Reject unrecognized execution settings before the command can be enabled
#[serde(default, deny_unknown_fields)]
pub struct WidgetPluginConfig {
    /// Plugin command executed by the widget worker
    pub command: CommandSpec,
    /// Maximum allowed command runtime before timeout (milliseconds)
    pub timeout_ms: u64,
    /// Maximum accepted stdout payload size before parse rejection
    pub max_output_bytes: usize,
}

impl WidgetPluginConfig {
    const DEFAULT_TIMEOUT_MS: u64 = 2_000;
    const DEFAULT_MAX_OUTPUT_BYTES: usize = 16 * 1024;
}

impl Default for WidgetPluginConfig {
    fn default() -> Self {
        Self {
            command: CommandSpec::direct("", std::iter::empty::<&str>()),
            timeout_ms: Self::DEFAULT_TIMEOUT_MS,
            max_output_bytes: Self::DEFAULT_MAX_OUTPUT_BYTES,
        }
    }
}

#[cfg(test)]
#[path = "tests/plugin.rs"]
mod tests;
