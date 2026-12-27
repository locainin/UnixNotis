//! Local-time headings share the visible panel's one-shot refresh timer

use std::time::{Duration, Instant};

use chrono::{
    format::{Fixed, Item, Numeric, StrftimeItems},
    DateTime, Local, Timelike,
};
use gtk::prelude::*;
use unixnotis_core::{
    css::hooks::panel_shell::{AFTERNOON, EVENING, MORNING, NIGHT},
    PanelConfig,
};

use crate::ui::panel::widgets::PanelWidgets;

const PERIODS: [&str; 4] = [MORNING, AFTERNOON, EVENING, NIGHT];

impl PanelWidgets {
    pub(in crate::ui) fn refresh_heading(&self, config: &PanelConfig) -> Option<Instant> {
        self.render_heading(config, Local::now().fixed_offset())
    }

    fn render_heading(
        &self,
        config: &PanelConfig,
        now: DateTime<chrono::FixedOffset>,
    ) -> Option<Instant> {
        let header = &self.header;
        let period = config.clock.then_some(match now.hour() {
            6..12 => MORNING,
            12..18 => AFTERNOON,
            18..22 => EVENING,
            _ => NIGHT,
        });
        for class in PERIODS {
            crate::ui::panel::set_class_state(&self.root, class, Some(class) == period);
        }

        for (label, text) in [
            (&header.title, &config.title),
            (&header.subtitle, &config.subtitle),
        ] {
            let mut rendered = String::new();
            // Parsed configs have already been checked, but direct callers can build any PanelConfig
            let value = if config.clock && now.format(text).write_to(&mut rendered).is_ok() {
                &rendered
            } else {
                text
            };
            if label.text().as_str() != value {
                label.set_text(value);
            }
        }
        header.subtitle.set_visible(!config.subtitle.is_empty());
        config
            .clock
            .then(|| Instant::now() + tick_delay(config, now.timestamp_millis()))
    }
}

fn tick_delay(config: &PanelConfig, millis: i64) -> Duration {
    // Inspect expanded directives so %T ticks every second and %%S stays literal
    let seconds = StrftimeItems::new(&config.title)
        .chain(StrftimeItems::new(&config.subtitle))
        .any(|item| {
            matches!(
                item,
                Item::Numeric(
                    Numeric::Second | Numeric::Nanosecond | Numeric::Timestamp,
                    _
                ) | Item::Fixed(
                    Fixed::RFC2822
                        | Fixed::RFC3339
                        | Fixed::Nanosecond
                        | Fixed::Nanosecond3
                        | Fixed::Nanosecond6
                        | Fixed::Nanosecond9
                        | Fixed::Internal(_)
                )
            )
        });
    let period = if seconds { 1000 } else { 60_000 };
    // Realign each tick so delayed dispatch never accumulates drift
    Duration::from_millis((period - millis.rem_euclid(period)).unsigned_abs())
}

#[cfg(test)]
#[path = "tests/clock.rs"]
mod tests;
