use std::str::FromStr;

use super::super::dnd::{DndClockTime, DndDuration};

#[test]
fn duration_parser_accepts_supported_units_and_rejects_invalid_bounds() {
    assert!(DndDuration::from_str("30m").is_ok());
    assert!(DndDuration::from_str("1h").is_ok());
    assert!(DndDuration::from_str("2d").is_ok());
    assert!(DndDuration::from_str("0m").is_err());
    assert!(DndDuration::from_str("30").is_err());
    assert!(DndDuration::from_str("366d").is_err());
}

#[test]
fn clock_parser_requires_exact_twenty_four_hour_time() {
    assert!(DndClockTime::from_str("08:00").is_ok());
    assert!(DndClockTime::from_str("23:59").is_ok());
    assert!(DndClockTime::from_str("24:00").is_err());
    assert!(DndClockTime::from_str("8:00").is_err());
    assert!(DndClockTime::from_str("08:0").is_err());
    assert!(DndClockTime::from_str("8am").is_err());
}

#[test]
fn clock_deadline_resolves_to_a_future_occurrence() {
    let now = jiff::Timestamp::now().as_second();
    let deadline = DndClockTime::from_str("08:00")
        .expect("valid clock")
        .deadline()
        .expect("next local occurrence");

    assert!(deadline > now);
    assert!(deadline <= now + 2 * 24 * 60 * 60);
}
