//! Notification text limits and image placement inside panel cards

use serde::{Deserialize, Serialize};

/// Position of the optional image relative to the message column
#[derive(Debug, Default, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PanelImagePlacement {
    #[default]
    Left,
    Right,
    Above,
    Below,
}

/// Bounded composition options for notification cards in the panel
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct PanelNotificationLayout {
    pub title_lines: u8,
    pub body_lines: u8,
    /// Place a single short action alongside horizontal message content
    pub inline_actions: bool,
    pub image_placement: PanelImagePlacement,
}

impl Default for PanelNotificationLayout {
    fn default() -> Self {
        // Omitted settings preserve the original compact card composition
        Self {
            title_lines: 2,
            body_lines: 5,
            inline_actions: false,
            image_placement: PanelImagePlacement::Left,
        }
    }
}
