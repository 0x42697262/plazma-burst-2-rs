//! Projection checks only. No expected state after the initial boundary seeds Rust.
extern crate std;

use crate::{Milliseconds, OfflineTime};
use serde::Deserialize;
use std::{env, fs, path::PathBuf, println, string::String, vec::Vec};

const FIELDS: usize = 40;
const CLOCKS: usize = 3;
const RADIX: u32 = 16;
const WIDTH: usize = 16;
const MAP: &str = "e58c0d7f7f483337c35e49d8855c9b0a7f4be20f48be8b2cce2803f1174b9893";
const SCENES: [&str; 5] = ["fall", "walk", "jump", "crouch", "wall"];
const RATES: [u8; 3] = [20, 30, 60];
const MODES: [&str; 2] = ["full", "lite"];
const COUNT: usize = 24;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Trace {
    schema: u8,
    build: String,
    browser: String,
    scene: String,
    map_hash: String,
    initial: State,
    count: usize,
    ticks: Vec<Tick>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tick {
    input: Input,
    expected: State,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    budget: u32,
    elapsed: u32,
    keys: Vec<String>,
    draws: Vec<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct State {
    counter: u32,
    vehicle: i32,
    rate: usize,
    lite: bool,
    grounded: bool,
    values: Vec<String>,
    draw_count: usize,
    origins: Vec<String>,
}

fn bits(raw: &str) -> Result<u64, &'static str> {
    if raw.len() != WIDTH || !raw.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("invalid bits");
    }
    u64::from_str_radix(raw, RADIX).map_err(|_| "bad hex")
}
fn factors(state: &State) -> Result<[u64; CLOCKS], &'static str> {
    if state.values.len() != FIELDS {
        return Err("incomplete state");
    }
    for value in &state.values {
        if !f64::from_bits(bits(value)?).is_finite() {
            return Err("nonfinite state");
        }
    }
    let [world, local, fixed, ..] = state.values.as_slice() else {
        return Err("missing clocks");
    };
    Ok([bits(world)?, bits(local)?, bits(fixed)?])
}

fn check(
    trace: &Trace,
    scope: &str,
    rate: usize,
    lite: bool,
    strict: bool,
) -> Result<(), &'static str> {
    assert_eq!(trace.schema, 1);
    assert_eq!(trace.build, "v1769098419");
    assert_eq!(trace.browser, "156.0.8078.4");
    assert_eq!(trace.map_hash, MAP);
    assert_eq!(trace.scene.strip_prefix("c0a-"), Some(scope));
    assert_eq!(trace.count, COUNT);
    assert_eq!(trace.ticks.len(), COUNT);
    let initial = &trace.initial;
    let [world, local, fixed] = factors(initial)?;
    assert_eq!(world, local);
    assert_eq!((initial.rate, initial.lite), (rate, lite));
    assert!(initial.origins.is_empty() && initial.draw_count == 0);
    let mut clock = OfflineTime {
        speed: f64::from_bits(world),
        world: f64::from_bits(world),
        fixed_base: f64::from_bits(fixed),
    };
    let mut previous = initial.counter;
    let mut unsupported = false;
    for (index, tick) in trace.ticks.iter().enumerate() {
        let number = index.saturating_add(1);
        let state = &tick.expected;
        let input = &tick.input;
        assert_eq!(previous.checked_add(1), Some(state.counter));
        previous = state.counter;
        assert_eq!((state.rate, state.lite), (rate, lite));
        assert!(
            input.budget > 0
                && input
                    .keys
                    .iter()
                    .all(|key| matches!(key.as_str(), "A" | "D" | "W" | "S"))
        );
        assert_eq!(state.draw_count, input.draws.len());
        assert_eq!(state.origins.len(), input.draws.len());
        for (origin, raw) in state.origins.iter().zip(&input.draws) {
            assert!((0.0..1.0).contains(&f64::from_bits(bits(raw)?)));
            if !unsupported && !supported(origin) {
                println!(
                    "{scope} rate={rate} lite={lite} tick={number} counter={} vehicle={} grounded={} unsupported={origin} bits={raw}",
                    state.counter, state.vehicle, state.grounded
                );
                unsupported = true;
                if strict {
                    return Err("unmodeled draw origin");
                }
            }
        }
        clock.advance(Milliseconds(input.elapsed));
        let actual = [
            clock.speed().to_bits(),
            clock.speed().to_bits(),
            clock.fixed_base().to_bits(),
        ];
        assert_eq!(
            factors(state)?,
            actual,
            "{scope} rate={rate} lite={lite} tick={number}"
        );
    }
    Ok(())
}

/// The two existing audio APIs cover only these branches of frame2.js.
/// Flash counterparts include MainTimeline.as:32917 for the footstep selector.
fn supported(origin: &str) -> bool {
    matches!(
        origin.split(':').nth(1),
        Some("36815" | "35816" | "35825" | "35833")
    )
}

fn matrix(strict: bool) -> Result<(), &'static str> {
    let root = PathBuf::from(env::var_os("PB2_CAPTURE").ok_or("set PB2_CAPTURE")?);
    for scene in SCENES {
        for (index, rate) in RATES.into_iter().enumerate() {
            for mode in MODES {
                let path = root
                    .join(std::format!("{scene}-{rate}-{mode}"))
                    .join(std::format!("{scene}.pb2trace"));
                let bytes = fs::read(path).map_err(|_| "missing capture")?;
                let trace = serde_json::from_slice(&bytes).map_err(|_| "bad schema")?;
                check(
                    &trace,
                    scene,
                    index.saturating_add(1),
                    mode == "lite",
                    strict,
                )?;
            }
        }
    }
    Ok(())
}
#[test]
#[ignore = "requires a local PB2_CAPTURE campaign matrix"]
fn campaign_clocks() -> Result<(), &'static str> {
    matrix(false)
}

#[test]
#[ignore = "frame2.js:33902 targeting and 24632 impact draws are missing in Rust"]
fn campaign_draw_coverage() -> Result<(), &'static str> {
    matrix(true)
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn mutation_run_checks_local_campaign_when_requested() -> Result<(), &'static str> {
    if env::var_os("PB2_MUTATION_CAMPAIGN").is_some() {
        return matrix(false);
    }
    Ok(())
}

#[test]
fn clock_encoding_and_local_draw_origins() {
    assert_eq!(bits("000000000000000a"), Ok(10));
    assert_eq!(bits("a"), Err("invalid bits"));
    assert_eq!(bits("000000000000000x"), Err("invalid bits"));
    for line in ["36815", "35816", "35825", "35833"] {
        assert!(supported(&std::format!("frame2.js:{line}:9")));
    }
    assert!(!supported("frame2.js:33902:9"));
    assert!(!supported("missing"));
}

#[test]
fn malformed_clock_projection_is_rejected() {
    let mut state = State {
        counter: 0,
        vehicle: -1,
        rate: 1,
        lite: false,
        grounded: false,
        values: std::vec![String::from("0000000000000000"); FIELDS],
        draw_count: 0,
        origins: Vec::new(),
    };
    assert_eq!(factors(&state), Ok([0; CLOCKS]));
    state.values.pop();
    assert_eq!(factors(&state), Err("incomplete state"));
    state.values.push(String::from("7ff0000000000000"));
    assert_eq!(factors(&state), Err("nonfinite state"));
}
