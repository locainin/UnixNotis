//! Local clock presentation and wall-time deadlines shared by the CLI and panel

use jiff::{
    civil::DateTime,
    fmt::strtime::{BrokenDownTime, Config, PosixCustom},
    tz::{AmbiguousOffset, TimeZone},
    ZonedDateTime,
};

/// Resolve the first real occurrence of this wall time strictly after a Unix timestamp
#[must_use]
pub fn local_deadline_after(zone: &TimeZone, local: DateTime, after: i64) -> Option<i64> {
    let occurrence = zone.to_ambiguous_timestamp(local);
    // A spring-forward gap has no occurrence. Never silently shift it to another clock time
    if matches!(occurrence.offset(), AmbiguousOffset::Gap { .. }) {
        return None;
    }
    let first = occurrence.earlier().ok()?.as_second();
    if first > after {
        return Some(first);
    }
    // A repeated hour may still have a future occurrence at the second offset
    let second = occurrence.later().ok()?.as_second();
    (second > after).then_some(second)
}

/// Return the formatted heading and whether its displayed time needs second ticks
#[must_use]
pub fn format_panel_clock(pattern: &str, now: &ZonedDateTime) -> Option<(String, bool)> {
    let mut seconds = false;
    let mut expanded = String::new();
    let mut copied = 0;
    let mut chars = pattern.char_indices();
    // Keep common patterns borrowed. Only expand shorthand outside literal %% pairs
    while let Some((start, _)) = chars.find(|&(_, ch)| ch == '%') {
        let (index, code) = chars.next()?;
        let directive = pattern[index..]
            .trim_start_matches(|ch: char| {
                ch.is_ascii_digit() || matches!(ch, '-' | '_' | '^' | '.')
            })
            .chars()
            .next()?;
        seconds |= matches!(
            directive,
            '+' | 'S' | 's' | 'T' | 'X' | 'c' | 'r' | 'f' | 'N'
        );
        let replacement = match code {
            '+' => "%Y-%m-%dT%H:%M:%S%.f%:z",
            'v' => "%e-%b-%Y",
            'f' => "%9f",
            // Headings display the numeric offset even on fixed-offset systems
            'Z' => "%:z",
            '#' => return None,
            _ => continue,
        };
        expanded.push_str(&pattern[copied..start]);
        expanded.push_str(replacement);
        copied = index + code.len_utf8();
    }
    let format = if copied == 0 {
        pattern
    } else {
        expanded.push_str(&pattern[copied..]);
        &expanded
    };
    let config = Config::new().custom(PosixCustom::new());
    let output = BrokenDownTime::from(now)
        .to_string_with_config(&config, format)
        .ok()?;
    Some((output, seconds))
}

#[cfg(test)]
#[path = "tests/time.rs"]
mod tests;
