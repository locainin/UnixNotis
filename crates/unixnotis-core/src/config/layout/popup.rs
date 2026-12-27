//! Popup layout configuration

use serde::{Deserialize, Serialize};

use super::{Anchor, Margins};

/// Longest automatic popup timer accepted by the freedesktop millisecond domain
pub const MAX_POPUP_TIMEOUT_MS: u64 = 2_147_483_647;

/// Controls where caller-supplied content images appear in a popup card
#[derive(
    Debug, Clone, Copy, Default, Deserialize, Serialize, Eq, PartialEq, zbus::zvariant::Type,
)]
#[serde(rename_all = "snake_case")]
#[zvariant(signature = "s")]
pub enum PopupImagePlacement {
    /// Keep the current message-first layout with media below text
    #[default]
    BelowBody,
    /// Put media between the title and the message body
    AboveBody,
    /// Keep the image out of popup cards while retaining it for the panel
    Hidden,
}

/// Chooses the GTK revealer animation used for popup entry and removal
#[derive(
    Debug, Clone, Copy, Default, Deserialize, Serialize, Eq, PartialEq, zbus::zvariant::Type,
)]
#[serde(rename_all = "snake_case")]
#[zvariant(signature = "s")]
pub enum PopupTransition {
    /// Fade the card in and out
    #[default]
    Fade,
    /// Reveal the card with a downward slide
    SlideDown,
    SlideUp,
    SlideLeft,
    SlideRight,
    /// Change visibility immediately
    None,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct PopupConfig {
    /// Ordered message rows inside the fixed identity and control frame
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<PopupLayout>,
    pub anchor: Anchor,
    pub margin: Margins,
    pub width: i32,
    pub spacing: i32,
    pub max_visible: usize,
    pub default_timeout_ms: u64,
    pub critical_timeout_ms: Option<u64>,
    pub pause_on_hover: bool,
    pub allow_click_through: bool,
    pub output: Option<String>,
    /// Maximum visible lines for notification summaries
    pub title_lines: u8,
    /// Show the relative time beside the application identity
    pub timestamp_visible: bool,
    /// Conversation avatar width and height in logical pixels, or zero to hide
    pub avatar_size: u8,
    /// Gap between message rows in logical pixels
    pub text_spacing: u8,
    /// Gap between the lead visual and message in logical pixels
    pub image_spacing: u8,
    /// Side of the content image slot in logical pixels
    pub thumbnail_size: u8,
    /// Optional global body limit; omitted keeps the kind-specific defaults
    pub body_lines: Option<u8>,
    /// Placement of caller-supplied content images in popup cards
    pub image_placement: PopupImagePlacement,
    /// Number of safe actions kept as direct buttons before the overflow menu
    pub max_primary_actions: usize,
    /// Animation used when popup cards enter or leave the stack
    pub transition: PopupTransition,
    /// Duration of the selected popup transition in milliseconds
    pub transition_duration_ms: u32,
}

impl Default for PopupConfig {
    fn default() -> Self {
        Self {
            layout: None,
            anchor: Anchor::TopRight,
            margin: Margins {
                top: 14,
                right: 18,
                bottom: 14,
                left: 18,
            },
            width: 360,
            spacing: 12,
            max_visible: 3,
            default_timeout_ms: 5000,
            critical_timeout_ms: None,
            pause_on_hover: true,
            allow_click_through: false,
            output: None,
            text_spacing: 2,
            image_spacing: 8,
            title_lines: 2,
            timestamp_visible: true,
            avatar_size: 46,
            thumbnail_size: 64,
            body_lines: None,
            image_placement: PopupImagePlacement::BelowBody,
            max_primary_actions: 2,
            transition: PopupTransition::Fade,
            transition_duration_ms: 200,
        }
    }
}

/// A part can be placed once, and unavailable content occupies no space
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PopupPart {
    Summary,
    Body,
    Image,
    Progress,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PopupLayout {
    #[serde(deserialize_with = "deserialize_rows")]
    pub rows: Vec<Vec<PopupPart>>,
}

fn deserialize_rows<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<Vec<Vec<PopupPart>>, D::Error> {
    // A string is a row on its own. Horizontal groups keep their explicit array
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Row {
        Single(PopupPart),
        Group(Vec<PopupPart>),
    }
    Vec::<Row>::deserialize(input).map(|rows| {
        rows.into_iter()
            .map(|row| match row {
                Row::Single(part) => vec![part],
                Row::Group(parts) => parts,
            })
            .collect()
    })
}

impl PopupLayout {
    pub(in crate::config) fn validate(&self) -> Result<(), String> {
        let mut seen = Vec::new();
        for row in &self.rows {
            if row.is_empty() {
                return Err("popups.layout.rows cannot contain an empty row".into());
            }
            for part in row {
                if seen.contains(part) {
                    return Err(format!("popups.layout.rows repeats {part:?}"));
                }
                seen.push(*part);
            }
        }
        if !seen.contains(&PopupPart::Summary) {
            return Err("popups.layout.rows must include summary".into());
        }
        Ok(())
    }
}
