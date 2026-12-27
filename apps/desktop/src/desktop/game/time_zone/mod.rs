//! The local time zone the window gives the page: the host's, as the
//! browser takes it (the `TZ` variable, else `/etc/localtime`), read once
//! from the system's time zone database. `new Date(year, month, day)`
//! reads it ([`pb2_game::local_time`]).
use jiff::Timestamp;
use jiff::tz::{Offset, TimeZone};
use num_traits::ToPrimitive;
use pb2_game::contact::State;
use pb2_game::local_time::{LocalTimeZone, ZoneChange};
use std::sync::OnceLock;

/// Milliseconds in a second.
const MILLISECONDS_PER_SECOND: f64 = 1000.0;

/// The last change kept: the start of the year 2500, in seconds since 1970.
/// A zone with daylight time changes twice a year with no end; past this
/// a date takes the offset of the last change kept.
const LAST_CHANGE_SECOND: i64 = 16_725_225_600;

/// The host's zone, read once.
static HOST_ZONE: OnceLock<LocalTimeZone> = OnceLock::new();

/// Give the game the host's local time zone where it holds another (a new
/// game starts with UTC).
pub(crate) fn supply(state: &mut State) {
    let zone = HOST_ZONE.get_or_init(|| zone_of(&TimeZone::system()));
    if state.local_time_zone != *zone {
        state.local_time_zone = zone.clone();
    }
}

/// The offset in milliseconds.
fn milliseconds_of(offset: Offset) -> f64 {
    f64::from(offset.seconds()) * MILLISECONDS_PER_SECOND
}

/// A zone's first offset and its changes up to [`LAST_CHANGE_SECOND`].
pub(crate) fn zone_of(zone: &TimeZone) -> LocalTimeZone {
    let first_offset = milliseconds_of(zone.to_offset(Timestamp::MIN));
    let changes = zone
        .following(Timestamp::MIN)
        .take_while(|change| change.timestamp().as_second() < LAST_CHANGE_SECOND)
        .filter_map(|change| {
            let at = change.timestamp().as_millisecond().to_f64()?;
            Some(ZoneChange {
                at,
                offset: milliseconds_of(change.offset()),
            })
        })
        .collect();
    LocalTimeZone {
        first_offset,
        changes,
    }
}

#[cfg(test)]
mod tests;
