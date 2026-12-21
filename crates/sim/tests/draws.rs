//! Test the per-tick contract for replaying recorded randomness.
//! Core slices keep inputs bounded. Expected origins stay in the checker.
#![forbid(unsafe_code)]
#![no_std]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Motion,
    Appearance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Tick(usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mismatch {
    tick: Tick,
    draw: usize,
    expected: Option<Origin>,
    actual: Option<Origin>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    IncompleteRecord {
        tick: Tick,
        values: usize,
        origins: usize,
    },
    InvalidValue {
        tick: Tick,
        draw: usize,
        bits: u64,
    },
    Order(Mismatch),
}

/// The simulation sees only a request function. An ignored error still fails
/// this tick and prevents later calls from obtaining any more values.
fn replay_tick(
    tick: Tick,
    values: &[f64],
    expected: &[Origin],
    run: impl FnOnce(&mut dyn FnMut(Origin) -> Result<f64, Failure>) -> Result<(), Failure>,
) -> Result<(), Failure> {
    if values.len() != expected.len() {
        return Err(Failure::IncompleteRecord {
            tick,
            values: values.len(),
            origins: expected.len(),
        });
    }
    for (index, value) in values.iter().enumerate() {
        if !(0.0..1.0).contains(value) {
            return Err(Failure::InvalidValue {
                tick,
                draw: index.saturating_add(1),
                bits: value.to_bits(),
            });
        }
    }

    let mut inputs = expected.iter().copied().zip(values.iter().copied());
    let mut failure = None;
    let mut draw = 0_usize;
    let result = run(&mut |actual| {
        if let Some(error) = failure {
            return Err(error);
        }
        draw = draw.saturating_add(1);
        match inputs.next() {
            Some((origin, value)) if origin == actual => Ok(value),
            record => {
                let error = Failure::Order(Mismatch {
                    tick,
                    draw,
                    expected: record.map(|(origin, _)| origin),
                    actual: Some(actual),
                });
                failure = Some(error);
                Err(error)
            }
        }
    });
    if let Some(error) = failure {
        return Err(error);
    }
    result?;
    if let Some((origin, _)) = inputs.next() {
        return Err(Failure::Order(Mismatch {
            tick,
            draw: draw.saturating_add(1),
            expected: Some(origin),
            actual: None,
        }));
    }
    Ok(())
}

fn check_tick(
    tick: Tick,
    values: &[f64],
    expected: &[Origin],
    requests: &[Origin],
    mut consume: impl FnMut(f64),
) -> Result<(), Failure> {
    replay_tick(tick, values, expected, |draw| {
        for request in requests {
            consume(draw(*request)?);
        }
        Ok(())
    })
}

const STEP: Tick = Tick(1);
const SAMPLES: [f64; 2] = [0.25, 0.75];
const ORIGINS: [Origin; 2] = [Origin::Motion, Origin::Appearance];

#[test]
fn matching_calls_receive_values_in_order() {
    let mut expected = SAMPLES.into_iter().map(f64::to_bits);

    let result = check_tick(STEP, &SAMPLES, &ORIGINS, &ORIGINS, |value| {
        assert_eq!(expected.next(), Some(value.to_bits()));
    });

    assert_eq!(result, Ok(()));
    assert_eq!(expected.next(), None);
}

#[test]
fn swapped_calls_fail_before_consumption_even_for_equal_values() {
    let reversed = [Origin::Appearance, Origin::Motion];
    let mut consumed = false;

    let result = check_tick(STEP, &[0.0; ORIGINS.len()], &ORIGINS, &reversed, |_| {
        consumed = true;
    });

    assert!(!consumed);
    assert_eq!(
        result,
        Err(Failure::Order(Mismatch {
            tick: STEP,
            draw: 1,
            expected: Some(Origin::Motion),
            actual: Some(Origin::Appearance)
        }))
    );
}

#[test]
fn extra_call_cannot_borrow_from_the_next_tick() {
    let result = check_tick(STEP, &[], &[], &[Origin::Motion], |_| {});

    assert_eq!(
        result,
        Err(Failure::Order(Mismatch {
            tick: STEP,
            draw: 1,
            expected: None,
            actual: Some(Origin::Motion)
        }))
    );
}

#[test]
fn unused_value_fails_at_the_first_missing_call() {
    const SECOND_DRAW: usize = 2;
    let result = check_tick(STEP, &SAMPLES, &ORIGINS, &[Origin::Motion], |_| {});

    assert_eq!(
        result,
        Err(Failure::Order(Mismatch {
            tick: STEP,
            draw: SECOND_DRAW,
            expected: Some(Origin::Appearance),
            actual: None
        }))
    );
}

#[test]
fn incomplete_record_fails_before_consumption() {
    let mut consumed = false;
    let result = check_tick(STEP, &SAMPLES, &[Origin::Motion], &ORIGINS, |_| {
        consumed = true;
    });

    assert!(!consumed);
    assert_eq!(
        result,
        Err(Failure::IncompleteRecord {
            tick: STEP,
            values: SAMPLES.len(),
            origins: 1
        })
    );
}

#[test]
fn invalid_samples_report_the_original_bits() {
    let requests = [Origin::Motion];
    for value in [f64::NEG_INFINITY, -1.0, 1.0, f64::INFINITY, f64::NAN] {
        let result = check_tick(STEP, &[value], &requests, &requests, |_| {});

        assert_eq!(
            result,
            Err(Failure::InvalidValue {
                tick: STEP,
                draw: 1,
                bits: value.to_bits()
            })
        );
    }
}

#[test]
fn first_draw_can_determine_whether_a_second_is_needed() {
    const THRESHOLD: f64 = 0.5;
    let mut observed = None;

    let result = replay_tick(STEP, &SAMPLES, &ORIGINS, |draw| {
        if draw(Origin::Motion)? < THRESHOLD {
            observed = Some(draw(Origin::Appearance)?.to_bits());
        }
        Ok(())
    });

    let [_, appearance] = SAMPLES;
    assert_eq!(result, Ok(()));
    assert_eq!(observed, Some(appearance.to_bits()));
}

#[test]
fn ignored_mismatch_blocks_subsequent_calls_and_fails_the_tick() {
    let expected = Failure::Order(Mismatch {
        tick: STEP,
        draw: 1,
        expected: Some(Origin::Motion),
        actual: Some(Origin::Appearance),
    });

    let result = replay_tick(STEP, &SAMPLES, &ORIGINS, |draw| {
        assert_eq!(draw(Origin::Appearance), Err(expected));
        assert_eq!(draw(Origin::Motion), Err(expected));
        Ok(())
    });

    assert_eq!(result, Err(expected));
}

#[test]
fn malformed_late_sample_prevents_any_simulation_work() {
    let mut started = false;

    let result = replay_tick(STEP, &[0.0, f64::NAN], &ORIGINS, |_| {
        started = true;
        Ok(())
    });

    assert!(!started);
    assert!(matches!(result, Err(Failure::InvalidValue { .. })));
}

#[test]
fn no_calls_are_required_for_an_empty_record() {
    assert_eq!(replay_tick(STEP, &[], &[], |_| Ok(())), Ok(()));
}
