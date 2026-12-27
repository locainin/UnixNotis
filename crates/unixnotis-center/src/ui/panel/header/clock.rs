//! Local-time headings share the visible panel's one-shot refresh timer

use std::time::{Duration, Instant};

use gtk::prelude::*;
use jiff::ZonedDateTime;
use unixnotis_core::{
    css::hooks::panel_shell::{AFTERNOON, EVENING, MORNING, NIGHT},
    PanelConfig,
};

use crate::ui::panel::widgets::PanelWidgets;

const PERIODS: [&str; 4] = [MORNING, AFTERNOON, EVENING, NIGHT];

impl PanelWidgets {
    pub(in crate::ui) fn refresh_heading(&self, config: &PanelConfig) -> Option<Instant> {
        self.render_heading(config, &ZonedDateTime::now())
    }

    fn render_heading(&self, config: &PanelConfig, now: &ZonedDateTime) -> Option<Instant> {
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

        let mut seconds = false;
        for (label, text) in [
            (&header.title, &config.title),
            (&header.subtitle, &config.subtitle),
        ] {
            // A directly constructed config can bypass the parser, so keep a literal fallback
            let rendered = config
                .clock
                .then(|| unixnotis_core::time::format_panel_clock(text, now))
                .flatten();
            let value = if let Some((ref value, needs_seconds)) = rendered {
                seconds |= needs_seconds;
                value.as_str()
            } else {
                text.as_str()
            };
            if label.text().as_str() != value {
                label.set_text(value);
            }
        }
        header.subtitle.set_visible(!config.subtitle.is_empty());
        config
            .clock
            .then(|| Instant::now() + tick_delay(seconds, now.timestamp().as_millisecond()))
    }
}

const fn tick_delay(seconds: bool, millis: i64) -> Duration {
    let period = if seconds { 1000 } else { 60_000 };
    // Realign each tick so delayed dispatch never accumulates drift
    Duration::from_millis((period - millis.rem_euclid(period)).unsigned_abs())
}

#[cfg(test)]
#[path = "tests/clock.rs"]
mod tests;
