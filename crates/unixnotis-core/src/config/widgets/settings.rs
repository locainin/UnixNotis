use serde::{Deserialize, Serialize};

use super::{
    CardWidgetConfig, SliderWidgetConfig, StatWidgetConfig, ToggleLayout, ToggleWidgetConfig,
};

/// Shared spacing profile for the built-in widget stack
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum WidgetDensity {
    /// Preserve roomy touch targets and section spacing
    Comfortable,
    /// Reduce non-interactive padding while keeping controls usable
    #[default]
    Compact,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct WidgetsConfig {
    /// Explicit mixed rows precede the remaining sections in panel order
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Vec<super::WidgetCell>>,
    /// Shared density profile applied before theme-specific CSS
    pub density: WidgetDensity,
    /// Horizontal and vertical gap between cells in each widget grid, in logical pixels
    pub grid_spacing: u32,
    /// Override vertical space between widget sections, otherwise follow density
    pub section_spacing: Option<u16>,
    /// Override vertical space between sliders, otherwise follow density
    pub slider_spacing: Option<u16>,
    pub volume: SliderWidgetConfig,
    pub brightness: SliderWidgetConfig,
    /// Controls whether toggle buttons expose GTK tooltips on hover
    pub toggle_tooltips: bool,
    /// Controls icon and label placement inside toggle cards
    pub toggle_layout: ToggleLayout,
    /// Fixed column count used by the toggle grid
    pub toggle_columns: usize,
    /// Fixed column count used by the stat grid
    pub stat_columns: usize,
    /// Fixed column count used by the card grid
    pub card_columns: usize,
    pub toggles: Vec<ToggleWidgetConfig>,
    pub stats: Vec<StatWidgetConfig>,
    pub cards: Vec<CardWidgetConfig>,
    pub refresh_interval_ms: u64,
    pub refresh_interval_slow_ms: u64,
}

impl WidgetsConfig {
    pub(in crate::config) fn validate_ids(&self) -> Result<(), String> {
        // Reserve IDs even for disabled widgets so enabling one cannot retarget a style
        let mut used = std::collections::HashSet::new();
        let mut check = |id, section: &str, index: Option<usize>| {
            let Some(id) = id else { return Ok(()) };
            if !crate::valid_style_id(id) {
                let slot = index.map(|i| format!("[{i}]")).unwrap_or_default();
                return Err(format!("widgets.{section}{slot}.id requires 1–64 ASCII letters, digits, underscores or hyphens"));
            }
            if !used.insert(id) {
                return Err(format!(
                    "duplicate widget id '{id}', use unique IDs across all widget sections"
                ));
            }
            Ok(())
        };
        check(self.volume.id.as_deref(), "volume", None)?;
        check(self.brightness.id.as_deref(), "brightness", None)?;
        for (i, item) in self.toggles.iter().enumerate() {
            check(item.id.as_deref(), "toggles", Some(i))?;
        }
        for (i, item) in self.stats.iter().enumerate() {
            check(item.id.as_deref(), "stats", Some(i))?;
        }
        for (i, item) in self.cards.iter().enumerate() {
            check(item.id.as_deref(), "cards", Some(i))?;
        }
        Ok(())
    }

    // Reset individual grids without constructing the full set of stock widgets
    pub(in crate::config) const DEFAULT_TOGGLE_COLUMNS: usize = 2;
    pub(in crate::config) const DEFAULT_STAT_COLUMNS: usize = 3;
    pub(in crate::config) const DEFAULT_CARD_COLUMNS: usize = 1;
}

impl Default for WidgetsConfig {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            // Compact density keeps the complete stock control set visible on common displays
            density: WidgetDensity::default(),
            grid_spacing: 8,
            section_spacing: None,
            slider_spacing: None,
            volume: SliderWidgetConfig::default_volume(),
            brightness: SliderWidgetConfig::default_brightness(),
            // Tooltips stay opt-in so compact panels do not add hover-only noise
            toggle_tooltips: false,
            toggle_layout: ToggleLayout::Horizontal,
            // Two wide toggle columns keep labels readable in a narrow side panel
            toggle_columns: Self::DEFAULT_TOGGLE_COLUMNS,
            // CPU, memory, and battery share one balanced status row
            stat_columns: Self::DEFAULT_STAT_COLUMNS,
            // Optional information cards receive the full width when enabled
            card_columns: Self::DEFAULT_CARD_COLUMNS,
            toggles: vec![
                ToggleWidgetConfig::default_wifi(),
                ToggleWidgetConfig::default_bluetooth(),
                ToggleWidgetConfig::default_airplane(),
                ToggleWidgetConfig::default_night(),
            ],
            stats: vec![
                StatWidgetConfig::default_cpu(),
                StatWidgetConfig::default_memory(),
                StatWidgetConfig::default_battery(),
            ],
            cards: vec![
                CardWidgetConfig::default_calendar(),
                CardWidgetConfig::default_weather(),
            ],
            refresh_interval_ms: 1000,
            refresh_interval_slow_ms: 3000,
        }
    }
}

#[cfg(test)]
#[path = "tests/settings.rs"]
mod tests;
