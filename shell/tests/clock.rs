use chrono::DateTime;
use greninja::clock::{Clock, until_next_minute};
use std::time::Duration;
#[test]
fn wall_clock_tracks_minutes_offsets_and_backwards_jumps() {
    let mut clock = Clock::default();
    for (time, expected, changed) in [
        ("2026-11-10T12:59:40+01:00", "12:59", true),
        ("2026-11-10T12:59:59+01:00", "12:59", false),
        ("2026-11-10T13:00:00+01:00", "13:00", true),
        ("2026-11-10T12:00:00+00:00", "12:00", true),
        ("2026-11-10T10:00:00+00:00", "10:00", true),
        ("2026-11-11T02:15:00+00:00", "02:15", true),
    ] {
        assert_eq!(
            clock.sample(DateTime::parse_from_rfc3339(time).unwrap()),
            changed
        );
        assert_eq!(clock.label, expected);
    }
    assert_eq!(clock.date, "Mercredi 11 novembre 2026");
    let mut tuesday = Clock::default();
    tuesday.sample(DateTime::parse_from_rfc3339("2026-11-10T12:59:40+01:00").unwrap());
    assert_eq!(tuesday.date, "Mardi 10 novembre 2026");
}

#[test]
fn until_next_minute_targets_exact_boundary_plus_margin() {
    let exact = DateTime::parse_from_rfc3339("2026-11-10T12:00:00+01:00").unwrap();
    assert_eq!(until_next_minute(exact), Duration::from_millis(60_020));

    let mid = DateTime::parse_from_rfc3339("2026-11-10T12:00:45.250+01:00").unwrap();
    assert_eq!(until_next_minute(mid), Duration::from_millis(14_770));

    let edge = DateTime::parse_from_rfc3339("2026-11-10T12:00:59.999+01:00").unwrap();
    assert_eq!(until_next_minute(edge), Duration::from_millis(21));
}
