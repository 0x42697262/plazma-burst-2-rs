//! Headless checks for the trace comparator using a hand-calculated example.
//! Only core types are needed. This example provides no game reference data.
#![forbid(unsafe_code)]
#![no_std]

mod support;

use crate::support::{START, State, TICK_COUNT, UNEVEN_TICKS, replay, replay_intervals};

const FIRST: State = State {
    vertical_position: 4.0,
    vertical_velocity: -1.0,
    ..START
};
const SECOND: State = State {
    vertical_position: 2.0,
    vertical_velocity: -2.0,
    ..START
};
const LANDED: State = State {
    vertical_position: 0.0,
    vertical_velocity: 0.0,
    is_grounded: true,
    ..START
};
const EXPECTED: [State; TICK_COUNT] = [FIRST, SECOND, LANDED, LANDED];

#[test]
fn example_covers_fall_landing_and_rest() {
    let [first, second, landing, rest] = EXPECTED;

    assert!(!first.is_grounded && !second.is_grounded);
    assert!(first.vertical_position < START.vertical_position);
    assert!(second.vertical_position < first.vertical_position);
    assert!(second.vertical_velocity < first.vertical_velocity);
    assert!(landing.is_grounded && rest.is_grounded);
    assert_eq!(
        landing.vertical_position.to_bits(),
        rest.vertical_position.to_bits()
    );
    assert_eq!(rest.vertical_velocity.to_bits(), 0.0_f64.to_bits());
    assert_eq!(
        rest.horizontal_position.to_bits(),
        START.horizontal_position.to_bits()
    );
    assert_eq!(
        rest.horizontal_velocity.to_bits(),
        START.horizontal_velocity.to_bits()
    );
}

#[derive(Debug, PartialEq, Eq)]
struct EntityId(u32);

#[derive(Debug, PartialEq, Eq)]
struct Tick(usize);

#[derive(Debug, PartialEq, Eq)]
enum Field {
    HorizontalPosition,
    VerticalPosition,
    HorizontalVelocity,
    VerticalVelocity,
    Grounded,
}

#[derive(Debug, PartialEq, Eq)]
enum Difference {
    Length {
        expected: usize,
        actual: usize,
    },
    State {
        tick: Tick,
        entity: EntityId,
        field: Field,
        expected: u64,
        actual: u64,
    },
}

impl State {
    fn bits(self, field: &Field) -> u64 {
        match field {
            Field::HorizontalPosition => self.horizontal_position.to_bits(),
            Field::VerticalPosition => self.vertical_position.to_bits(),
            Field::HorizontalVelocity => self.horizontal_velocity.to_bits(),
            Field::VerticalVelocity => self.vertical_velocity.to_bits(),
            Field::Grounded => u64::from(self.is_grounded),
        }
    }
}

/// Tick one is the first completed step. Field order breaks ties within a tick.
fn compare(entity: EntityId, expected: &[State], actual: &[State]) -> Result<(), Difference> {
    for (index, (reference, observed)) in expected.iter().zip(actual).enumerate() {
        for field in [
            Field::HorizontalPosition,
            Field::VerticalPosition,
            Field::HorizontalVelocity,
            Field::VerticalVelocity,
            Field::Grounded,
        ] {
            let expected = reference.bits(&field);
            let actual = observed.bits(&field);
            if expected != actual {
                return Err(Difference::State {
                    tick: Tick(index.saturating_add(1)),
                    entity,
                    field,
                    expected,
                    actual,
                });
            }
        }
    }
    if expected.len() != actual.len() {
        return Err(Difference::Length {
            expected: expected.len(),
            actual: actual.len(),
        });
    }
    Ok(())
}

const BODY: EntityId = EntityId(1);
#[test]
fn intact_example_matches_every_step() {
    assert_eq!(compare(BODY, &EXPECTED, &replay()), Ok(()));
}

#[test]
fn one_bit_change_reports_the_intermediate_tick_and_both_patterns() {
    const SECOND_TICK: Tick = Tick(2);
    let mut changed = EXPECTED;
    let [_, second, _, _] = &mut changed;
    let actual = second.vertical_velocity.to_bits();
    let expected = actual ^ 1;
    second.vertical_velocity = f64::from_bits(expected);

    let result = compare(BODY, &changed, &replay());

    assert_eq!(
        result,
        Err(Difference::State {
            tick: SECOND_TICK,
            entity: BODY,
            field: Field::VerticalVelocity,
            expected,
            actual
        })
    );
}

#[test]
fn signed_zero_precedes_later_differences() {
    let mut changed = EXPECTED;
    let [first, second, _, _] = &mut changed;
    first.horizontal_velocity = -0.0;
    second.horizontal_position = 0.0;

    let result = compare(BODY, &changed, &replay());

    assert_eq!(
        result,
        Err(Difference::State {
            tick: Tick(1),
            entity: BODY,
            field: Field::HorizontalVelocity,
            expected: (-0.0_f64).to_bits(),
            actual: 0.0_f64.to_bits()
        })
    );
}

#[test]
fn resting_tick_checks_ground_contact() {
    let mut changed = EXPECTED;
    let [_, _, _, rest] = &mut changed;
    rest.is_grounded = false;

    let result = compare(BODY, &changed, &replay());

    assert_eq!(
        result,
        Err(Difference::State {
            tick: Tick(TICK_COUNT),
            entity: BODY,
            field: Field::Grounded,
            expected: 0,
            actual: 1
        })
    );
}

#[test]
fn missing_resting_tick_fails_even_when_the_prefix_matches() {
    let [first, second, landing, _] = replay();
    let shortened = [first, second, landing];

    assert_eq!(
        compare(BODY, &EXPECTED, &shortened),
        Err(Difference::Length {
            expected: TICK_COUNT,
            actual: shortened.len()
        })
    );
}

/// Half a unit gives velocity -0.5 and displacement -0.25. A paused
/// step leaves both unchanged. The next 1.5 units move the body down three.
#[test]
fn uneven_intervals_preserve_velocity_across_a_pause() {
    const BEFORE_PAUSE: State = State {
        vertical_position: 4.75,
        vertical_velocity: -0.5,
        ..START
    };
    const RESUMED: State = State {
        vertical_position: 1.75,
        vertical_velocity: -2.0,
        ..START
    };
    let expected = [BEFORE_PAUSE, BEFORE_PAUSE, RESUMED, LANDED, LANDED];

    let observed = replay_intervals(UNEVEN_TICKS);

    assert_eq!(compare(BODY, &expected, &observed), Ok(()));
}

#[test]
fn repeated_replay_preserves_every_bit() {
    let first = replay();
    let second = replay();

    assert_eq!(compare(BODY, &first, &second), Ok(()));
}

#[test]
fn equal_nan_payloads_match_and_different_payloads_fail() {
    const QUIET_NAN: u64 = 0x7ff8_0000_0000_0000;
    let sample = State {
        horizontal_position: f64::from_bits(QUIET_NAN),
        ..START
    };
    let changed = State {
        horizontal_position: f64::from_bits(QUIET_NAN | 1),
        ..START
    };

    assert_eq!(compare(BODY, &[sample], &[sample]), Ok(()));
    assert_eq!(
        compare(BODY, &[sample], &[changed]),
        Err(Difference::State {
            tick: Tick(1),
            entity: BODY,
            field: Field::HorizontalPosition,
            expected: QUIET_NAN,
            actual: QUIET_NAN | 1
        })
    );
}
