//! The page's local time zone ([`pb2_game::local_time`]) and case 394,
//! which makes a date in it, on hand-built triggers: a zone east of UTC,
//! and the skipped and repeated midnights of a zone with daylight time.
//! The zones map (target/custom-trigger93) replays the same dates in
//! `America/Havana`.
#![expect(
    clippy::float_cmp,
    reason = "The offsets and times are whole milliseconds"
)]
#![expect(clippy::expect_used, reason = "Hand-built levels")]

use pb2_game::atom::World;
use pb2_game::contact::{Events, State};
use pb2_game::level_variables::{VariableValue, read_variable};
use pb2_game::local_time::{LocalTimeZone, ZoneChange};
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::level::{ActionTarget, Level, MapText, TriggerRecord};
use pb2_game::region::{Trigger, UseTarget};
use pb2_game::trigger::{Clock, Game, exec_trigger};

/// `performance.now()` reads given to one run.
const STANDING_READS: usize = 64;

/// Milliseconds in an hour.
const HOUR: f64 = 3_600_000.0;

/// Nine hours east of UTC.
const EAST_OFFSET: f64 = 9.0 * HOUR;

/// Five hours west of UTC, standard time of the zone with daylight time.
const STANDARD_OFFSET: f64 = -5.0 * HOUR;

/// Four hours west of UTC, its daylight time.
const DAYLIGHT_OFFSET: f64 = -4.0 * HOUR;

/// 8 March 2020 at 5:00 UTC, where daylight time starts at local midnight.
const DAYLIGHT_STARTS: f64 = 1_583_643_600_000.0;

/// 1 November 2020 at 5:00 UTC, where daylight time ends at local 1:00.
const DAYLIGHT_ENDS: f64 = 1_604_206_800_000.0;

/// 1 January 2020 at 0:00 UTC.
const NEW_YEAR_2020: f64 = 1_577_836_800_000.0;

/// 8 March 2020 at 0:00 UTC.
const MARCH_8_2020: f64 = 1_583_625_600_000.0;

/// 1 November 2020 at 0:00 UTC.
const NOVEMBER_1_2020: f64 = 1_604_188_800_000.0;

/// The latest time a date holds.
const MAX_TIME: f64 = 8.64e15;

/// The zone with daylight time: standard time, then daylight time from
/// [`DAYLIGHT_STARTS`] to [`DAYLIGHT_ENDS`].
fn daylight_zone() -> LocalTimeZone {
    LocalTimeZone {
        first_offset: STANDARD_OFFSET,
        changes: vec![
            ZoneChange {
                at: DAYLIGHT_STARTS,
                offset: DAYLIGHT_OFFSET,
            },
            ZoneChange {
                at: DAYLIGHT_ENDS,
                offset: STANDARD_OFFSET,
            },
        ],
    }
}

/// Run case 394 on each date text in `zone`: variable `d` takes the
/// text (case 100), then `t` the time; the times, in order.
fn date_times(zone: &LocalTimeZone, dates: &[&str]) -> Vec<VariableValue> {
    let text = |value: &str| ActionTarget::Text(MapText::Text(value.to_owned()));
    dates
        .iter()
        .map(|date| {
            let mut state = State {
                main_timeline_frame: FrameLabel::Gaming.frame(),
                performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
                local_time_zone: zone.clone(),
                ..State::default()
            };
            let mut world = World {
                triggers: vec![Some(Trigger {
                    enabledd: true,
                    maxcalls: -1.0,
                    region_call_flag: None,
                })],
                ..World::default()
            };
            let mut level = Level {
                triggers: vec![TriggerRecord {
                    actions_total: 2.0,
                    actions_type: vec![100.0, 394.0],
                    actions_target_a: vec![text("d"), text("t")],
                    actions_target_b: vec![text(date), text("d")],
                    uid: MapText::Text("#t".to_owned()),
                    ..TriggerRecord::default()
                }],
                ..Level::default()
            };
            let mut events = Events::default();
            let ran = exec_trigger(
                &mut Game {
                    state: &mut state,
                    world: &mut world,
                    level: &mut level,
                    events: &mut events,
                    clock: Clock(&|| 0.0, None),
                },
                &UseTarget::Index(0.0),
            );
            assert_eq!(ran, Some(true));
            read_variable(&state.level_variables, "t").expect("t is set")
        })
        .collect()
}

/// A date east of UTC is earlier by the offset; the last day a date holds
/// is one in UTC, and with the offset taken off its time is in range.
#[test]
fn a_date_east_of_utc_is_earlier_by_its_offset() {
    let times = date_times(
        &LocalTimeZone::fixed(EAST_OFFSET),
        &["2020,0,1", "275760,8,13"],
    );
    assert_eq!(
        times,
        vec![
            VariableValue::Number(NEW_YEAR_2020 - EAST_OFFSET),
            VariableValue::Number(MAX_TIME - EAST_OFFSET),
        ]
    );
}

/// UTC is the zone a host supplies none.
#[test]
fn the_default_zone_is_utc() {
    let times = date_times(&LocalTimeZone::default(), &["2020,0,1"]);
    assert_eq!(times, vec![VariableValue::Number(NEW_YEAR_2020)]);
}

/// The midnight daylight time skips takes standard time, the offset before
/// the change, so it is 1:00 daylight time; the midnight the end of
/// daylight time repeats takes daylight time, the first of the two.
#[test]
fn a_skipped_or_repeated_midnight_takes_the_offset_before_the_change() {
    let times = date_times(&daylight_zone(), &["2020,2,8", "2020,10,1", "2020,6,1"]);
    assert_eq!(
        times,
        vec![
            VariableValue::Number(MARCH_8_2020 - STANDARD_OFFSET),
            VariableValue::Number(NOVEMBER_1_2020 - DAYLIGHT_OFFSET),
            VariableValue::Number(1_593_576_000_000.0),
        ]
    );
}

/// The offset of local times on each side of a change.
#[test]
fn the_offset_follows_the_changes() {
    let zone = daylight_zone();
    assert_eq!(zone.local_offset(NEW_YEAR_2020), STANDARD_OFFSET);
    assert_eq!(
        zone.local_offset(DAYLIGHT_STARTS + DAYLIGHT_OFFSET),
        DAYLIGHT_OFFSET
    );
    assert_eq!(
        zone.local_offset(DAYLIGHT_STARTS + DAYLIGHT_OFFSET - 1.0),
        STANDARD_OFFSET
    );
    assert_eq!(
        zone.local_offset(DAYLIGHT_ENDS + DAYLIGHT_OFFSET - 1.0),
        DAYLIGHT_OFFSET
    );
    assert_eq!(
        zone.local_offset(DAYLIGHT_ENDS + DAYLIGHT_OFFSET),
        STANDARD_OFFSET
    );
    assert!(zone.to_utc(f64::NAN).is_nan());
}
