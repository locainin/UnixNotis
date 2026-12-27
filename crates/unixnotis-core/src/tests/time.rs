use super::*;
use jiff::civil::date;

#[test]
fn skipped_and_repeated_hours_use_only_real_future_instants() {
    let eastern = TimeZone::posix("EST5EDT,M3.2.0,M11.1.0").expect("Eastern time rules");
    let gap = date(2026, 3, 8).at(2, 30, 0, 0);
    assert_eq!(local_deadline_after(&eastern, gap, 0), None);

    let repeated = date(2026, 11, 1).at(1, 30, 0, 0);
    let first = local_deadline_after(&eastern, repeated, 0).expect("summer time");
    let second = local_deadline_after(&eastern, repeated, first).expect("standard time");
    assert_eq!(second - first, 3600);
    assert_eq!(local_deadline_after(&eastern, repeated, second), None);
}

#[test]
fn clock_expands_composites_and_keeps_escaped_percents_literal() {
    let now = jiff::Timestamp::UNIX_EPOCH.to_zoned_datetime(TimeZone::UTC);
    for (format, output, seconds) in [
        ("%H:%M %%S", "00:00 %S", false),
        ("%T %s", "00:00:00 0", true),
        ("%v", " 1-Jan-1970", false),
        ("%+ %%+", "1970-01-01T00:00:00+00:00 %+", true),
        ("%f", "000000000", true),
        ("%r", "12:00:00 AM", true),
    ] {
        assert_eq!(
            format_panel_clock(format, &now),
            Some((output.to_owned(), seconds)),
            "{format}"
        );
    }
}
