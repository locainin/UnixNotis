//! Bounded, CSS-owned decoration space around notification cards

use serde::{Deserialize, Serialize};

/// Reserved pixels above and below a notification card
///
/// The slots are intentionally geometry-only. CSS decides how a slot looks, which keeps local
/// SVG and PNG loading on the existing theme CSS path and avoids a second asset pipeline
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(default)]
pub struct NotificationDecorationConfig {
    /// Space reserved above the card for a decorative CSS layer
    pub top_height: u16,
    /// Space reserved below the card for a decorative CSS layer
    pub bottom_height: u16,
}
