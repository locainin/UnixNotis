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

/// Initial presentation of messages from the same application
#[derive(Debug, Default, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NotificationGrouping {
    #[default]
    Collapsed,
    Expanded,
    /// Preserve arrival order within the active and history lists
    Flat,
}

/// Bounded composition options for notification cards in the panel
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct PanelNotificationLayout {
    pub grouping: NotificationGrouping,
    /// Maximum rear silhouettes behind a collapsed preview
    pub stack_layers: u8,
    /// Space below each header or card in logical pixels
    pub row_spacing: u8,
    /// Side of the conversation avatar slot in logical pixels
    pub avatar_size: u8,
    /// Gap between message rows in logical pixels
    pub text_spacing: u8,
    /// Gap between the lead visual and message in logical pixels
    pub image_spacing: u8,
    /// Side of the content image or decorative sender slot in logical pixels
    pub thumbnail_size: u8,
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
            grouping: NotificationGrouping::default(),
            stack_layers: 2,
            row_spacing: 8,
            avatar_size: 56,
            thumbnail_size: 56,
            text_spacing: 2,
            image_spacing: 8,
            title_lines: 2,
            body_lines: 5,
            inline_actions: false,
            image_placement: PanelImagePlacement::Left,
        }
    }
}
