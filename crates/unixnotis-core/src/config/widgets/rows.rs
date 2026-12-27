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
    /// Grid that owns this target when it is outside a custom row
    #[must_use]
    pub const fn section(self) -> PanelWidgetSection {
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
    ///
    /// # Errors
    ///
    /// Reports disabled, missing and ambiguous targets with their configuration positions
    pub fn widget_target(&self, name: &str) -> Result<WidgetTarget, String> {
        use PanelWidgetSection as Section;
        use WidgetTarget as Target;
        match name {
            "media" => Ok(Target::Section(Section::Media)),
            "sliders" => Ok(Target::Section(Section::Sliders)),
            "stats" => Ok(Target::Section(Section::Stats)),
            "toggles" => Ok(Target::Section(Section::Toggles)),
            "cards" => Ok(Target::Section(Section::Cards)),
            "volume" if self.volume.enabled => Ok(Target::Volume),
            "brightness" if self.brightness.enabled => Ok(Target::Brightness),
            "volume" | "brightness" => {
                Err(format!("is disabled. Set widgets.{name}.enabled = true"))
            }
            _ => match name.split_once('.') {
                Some(("stat", key)) => slot(
                    "stat",
                    key,
                    self.stats.iter().map(|s| (s.enabled, s.kind.as_deref())),
                )
                .map(Target::Stat),
                Some(("toggle", key)) => slot(
                    "toggle",
                    key,
                    self.toggles.iter().map(|t| (t.enabled, t.kind.as_deref())),
                )
                .map(Target::Toggle),
                Some(("card", key)) => slot(
                    "card",
                    key,
                    self.cards.iter().map(|c| (c.enabled, c.kind.as_deref())),
                )
                .map(Target::Card),
                _ => Err(
                    "is unknown. Use a section, volume, brightness, stat.*, toggle.* or card.*"
                        .into(),
                ),
            },
        }
        .map_err(|reason| format!("widgets.rows target '{name}' {reason}"))
    }

    pub(in crate::config) fn validate_rows(&self) -> Result<(), String> {
        if !self.rows.is_empty() {
            self.check_group(&self.rows, 0, &mut Vec::new())?;
        }
        Ok(())
    }

    pub(in crate::config) fn remove_unavailable_volume(&mut self) {
        // Drop empty containers as well so the effective layout still round-trips
        fn prune(rows: &mut Vec<Vec<WidgetCell>>) {
            rows.retain_mut(|row| {
                row.retain_mut(|cell| match cell {
                    WidgetCell::Name(name) | WidgetCell::Spanned { widget: name, .. } => {
                        name != "volume"
                    }
                    WidgetCell::Group { rows, .. } => {
                        prune(rows);
                        !rows.is_empty()
                    }
                });
                !row.is_empty()
            });
        }
        prune(&mut self.rows);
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
                        if group.len() > 48 || !crate::valid_style_id(group) {
                            return Err("widgets.rows group names need 1–48 letters, digits, underscores or hyphens".into());
                        }
                        self.check_group(rows, depth + 1, used)?;
                    }
                    WidgetCell::Name(name) | WidgetCell::Spanned { widget: name, .. } => {
                        let target = self.widget_target(name)?;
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

fn slot<'a>(
    family: &str,
    key: &str,
    items: impl ExactSizeIterator<Item = (bool, Option<&'a str>)> + Clone,
) -> Result<i32, String> {
    // Disabled entries keep their config position but have no FlowBox child
    let position = key.parse::<usize>().ok();
    let mut found = None;
    let mut disabled = None;
    let mut visible = 0;
    for (index, (enabled, kind)) in items.clone().enumerate() {
        let number = index + 1;
        let matches = position.map_or(!key.is_empty() && kind == Some(key), |n| n == number);
        if enabled {
            if matches {
                if let Some((first, _)) = found {
                    return Err(format!(
                        "is ambiguous. Use {family}.{first} or {family}.{number}"
                    ));
                }
                found = Some((number, visible));
            }
            visible += 1;
        } else if matches {
            disabled = Some(number);
        }
    }
    if let Some((_, slot)) = found {
        return Ok(slot);
    }
    if let Some(number) = disabled {
        return Err(format!(
            "is disabled. Set enabled = true on entry {number} in widgets.{family}s"
        ));
    }
    if position.is_some() {
        return Err(format!(
            "is out of range. Positions start at 1 and widgets.{family}s has only {} entries",
            items.len()
        ));
    }

    // Build examples only for errors, using positions even when kinds are repeated
    let options = items
        .enumerate()
        .filter(|(_, (enabled, _))| *enabled)
        .map(|(index, (_, kind))| {
            let number = index + 1;
            match kind {
                Some(kind) => format!("{family}.{number} ({family}.{kind})"),
                None => format!("{family}.{number}"),
            }
        })
        .collect::<Vec<_>>();
    if options.is_empty() {
        return Err(format!("has no enabled entries in widgets.{family}s"));
    }
    Err(format!(
        "is unknown. Enabled entries include {}",
        options.join(", ")
    ))
}
