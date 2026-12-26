//! Mixed widget rows share the same enabled-item indices as the GTK grids

use serde::{Deserialize, Serialize};

use super::WidgetsConfig;
use crate::PanelWidgetSection;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(untagged, deny_unknown_fields)]
pub enum WidgetCell {
    Name(String),
    Spanned {
        widget: String,
        span: u8,
    },
    Group {
        group: String,
        rows: Vec<Vec<Self>>,
        #[serde(default = "single_column")]
        span: u8,
    },
}

const fn single_column() -> u8 {
    1
}

impl WidgetCell {
    #[must_use]
    pub const fn span(&self) -> u8 {
        match self {
            Self::Name(_) => 1,
            Self::Spanned { span, .. } | Self::Group { span, .. } => *span,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetTarget {
    Section(PanelWidgetSection),
    Volume,
    Brightness,
    Toggle(i32),
    Stat(i32),
    Card(i32),
}

impl WidgetTarget {
    const fn section(self) -> PanelWidgetSection {
        match self {
            Self::Section(section) => section,
            Self::Volume | Self::Brightness => PanelWidgetSection::Sliders,
            Self::Toggle(_) => PanelWidgetSection::Toggles,
            Self::Stat(_) => PanelWidgetSection::Stats,
            Self::Card(_) => PanelWidgetSection::Cards,
        }
    }

    fn overlaps(self, other: Self) -> bool {
        self == other
            || (self.section() == other.section()
                && (matches!(self, Self::Section(_)) || matches!(other, Self::Section(_))))
    }
}

impl WidgetsConfig {
    /// Resolve a kind or one-based config position to a zero-based visible grid slot
    #[must_use]
    pub fn widget_target(&self, name: &str) -> Option<WidgetTarget> {
        use PanelWidgetSection as Section;
        use WidgetTarget as Target;
        match name {
            "media" => Some(Target::Section(Section::Media)),
            "sliders" => Some(Target::Section(Section::Sliders)),
            "stats" => Some(Target::Section(Section::Stats)),
            "toggles" => Some(Target::Section(Section::Toggles)),
            "cards" => Some(Target::Section(Section::Cards)),
            "volume" if self.volume.enabled => Some(Target::Volume),
            "brightness" if self.brightness.enabled => Some(Target::Brightness),
            _ => {
                let (family, key) = name.split_once('.')?;
                match family {
                    "stat" => slot(
                        key,
                        self.stats.iter().map(|s| (s.enabled, s.kind.as_deref())),
                    )
                    .map(Target::Stat),
                    "toggle" => slot(
                        key,
                        self.toggles.iter().map(|t| (t.enabled, t.kind.as_deref())),
                    )
                    .map(Target::Toggle),
                    "card" => slot(
                        key,
                        self.cards.iter().map(|c| (c.enabled, c.kind.as_deref())),
                    )
                    .map(Target::Card),
                    _ => None,
                }
            }
        }
    }

    pub(in crate::config) fn validate_rows(&self) -> Result<(), String> {
        if !self.rows.is_empty() {
            self.check_group(&self.rows, 0, &mut Vec::new())?;
        }
        Ok(())
    }

    fn check_group(
        &self,
        rows: &[Vec<WidgetCell>],
        depth: u8,
        used: &mut Vec<WidgetTarget>,
    ) -> Result<(), String> {
        if depth > 3 {
            return Err("widgets.rows groups are too deep (maximum 3 nested groups)".into());
        }
        if rows.is_empty() || rows.iter().any(Vec::is_empty) {
            return Err("widgets.rows cannot contain empty rows or groups".into());
        }
        for row in rows {
            let mut columns = 0_u16;
            for cell in row {
                columns += u16::from(cell.span());
                if cell.span() == 0 || columns > 12 {
                    return Err(
                        "widgets.rows needs positive spans totaling at most 12 per row".into(),
                    );
                }
                match cell {
                    WidgetCell::Group { group, rows, .. } => {
                        // Named groups share the layout prefix with the structural CSS hooks
                        if matches!(group.as_str(), "row" | "group") {
                            return Err(format!(
                                "widgets.rows group name '{group}' is reserved for layout styles"
                            ));
                        }
                        if !(1..=48).contains(&group.len())
                            || !group
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                        {
                            return Err("widgets.rows group names need 1–48 letters, digits, underscores or hyphens".into());
                        }
                        self.check_group(rows, depth + 1, used)?;
                    }
                    WidgetCell::Name(name) | WidgetCell::Spanned { widget: name, .. } => {
                        let target = self.widget_target(name).ok_or_else(|| format!("widgets.rows target '{name}' is unknown, disabled or ambiguous. Use an enabled kind or a one-based position such as stat.2"))?;
                        if used.iter().any(|item| item.overlaps(target)) {
                            return Err(format!(
                                "widgets.rows target '{name}' overlaps an earlier placement"
                            ));
                        }
                        used.push(target);
                    }
                }
            }
        }
        Ok(())
    }
}

fn slot<'a>(key: &str, items: impl Iterator<Item = (bool, Option<&'a str>)>) -> Option<i32> {
    // Disabled entries keep their configuration position but have no FlowBox child
    let position = key.parse::<usize>().ok();
    let mut found = None;
    let visible = items.enumerate().filter(|(_, (enabled, _))| *enabled);
    for (index, (original, (_, kind))) in visible.enumerate() {
        let matches = match position {
            Some(number) => number == original + 1,
            None => !key.is_empty() && kind == Some(key),
        };
        if matches {
            // Repeated kinds require an explicit position
            if found.is_some() {
                return None;
            }
            found = i32::try_from(index).ok();
        }
    }
    found
}
