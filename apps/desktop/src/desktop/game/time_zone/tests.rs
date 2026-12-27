//! The host's zone as the game takes it.
#![expect(
    clippy::float_cmp,
    reason = "The offsets and times are whole milliseconds"
)]
#![expect(clippy::expect_used, reason = "A fixed rule")]
use crate::desktop::game::time_zone::{supply, zone_of};
use jiff::tz::TimeZone;
use pb2_game::contact::State;

/// Cuba's rule: -5, with daylight time, -4, from the second Sunday of
/// March at 0:00 to the first Sunday of November at 1:00.
const CUBA_RULE: &str = "CST5CDT,M3.2.0/0,M11.1.0/1";

/// Milliseconds in an hour.
const HOUR: f64 = 3_600_000.0;

/// 8 March 2020 at 0:00 and 1 July 2020 at 0:00, as if local were UTC.
const MARCH_8_2020: f64 = 1_583_625_600_000.0;
const JULY_1_2020: f64 = 1_593_561_600_000.0;

/// The changes of 2020 come out at their UTC times, and the offsets of the
/// local dates around them are the zone's.
#[test]
fn a_zone_with_daylight_time_keeps_its_changes() {
    let zone = zone_of(&TimeZone::posix(CUBA_RULE).expect("the rule parses"));
    assert_eq!(zone.first_offset, -5.0 * HOUR);
    assert!(
        zone.changes
            .iter()
            .any(|change| change.at == 1_583_643_600_000.0 && change.offset == -4.0 * HOUR)
    );
    assert!(
        zone.changes
            .iter()
            .any(|change| change.at == 1_604_206_800_000.0 && change.offset == -5.0 * HOUR)
    );
    assert_eq!(zone.local_offset(MARCH_8_2020), -5.0 * HOUR);
    assert_eq!(zone.local_offset(JULY_1_2020), -4.0 * HOUR);
}

/// A game given the host's zone keeps it, and a new game gets it again.
#[test]
fn the_host_zone_is_supplied() {
    let mut state = State::default();
    supply(&mut state);
    let host = state.local_time_zone.clone();
    let mut fresh = State::default();
    supply(&mut fresh);
    assert_eq!(fresh.local_time_zone, host);
}
