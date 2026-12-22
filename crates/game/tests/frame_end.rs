//! Hand-built checks of `get_fps` (frame2.js:5535–5637) and the end of the
//! frame's world step (41527–41605). No capture samples `get_fps`. Each
//! expected value is the original's arithmetic written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    reason = "Hand-built states compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, Player, State};
use pb2_game::fps::{FrameRate, get_fps};
use pb2_game::frame_end::end_world_step;

fn timed(gspeed: f64) -> State {
    State {
        fps_now: 1000.0,
        gspeed,
        gspeed2: gspeed,
        wspeed: gspeed,
        ..State::default()
    }
}

/// The speeds are the time since the last frame in ticks, a quarter of
/// it with three quarters of the old speed.
#[test]
fn speeds_follow_the_frame_time() {
    let mut state = timed(1.0);
    let mut clock = || 1050.0;
    assert_eq!(get_fps(&mut state, &mut clock), Some(()));
    let speed = (50.0 / (1000.0 / 30.0) + 1.0 * 3.0) / 4.0;
    assert_eq!(state.fps_last, 1000.0);
    assert_eq!(state.fps_now, 1050.0);
    assert_eq!(state.frame_rate.fps_delta, 50.0);
    assert_eq!(state.gspeed, speed);
    assert_eq!(state.gspeed2, speed);
    assert_eq!(state.wspeed, speed);
}

/// The time shift with `CAMPAIGN_ABILITY` 1 quarters `gspeed` and halves
/// `gspeed2`; in single player both are capped at 2 and kept above 0.01.
#[test]
fn time_shift_and_caps() {
    let mut state = State {
        timeshift: 1.0,
        allow_timeshift: true,
        ..timed(1.0)
    };
    let mut clock = || 1050.0;
    assert_eq!(get_fps(&mut state, &mut clock), Some(()));
    let speed = (50.0 / (1000.0 / 30.0) + 3.0) / 4.0;
    assert_eq!(state.gspeed, speed * 0.25);
    assert_eq!(state.gspeed2, speed * 0.5);
    let mut slow = timed(0.0);
    let mut long_frame = || 1000.0 + 10_000.0;
    assert_eq!(get_fps(&mut slow, &mut long_frame), Some(()));
    assert_eq!(slow.gspeed, 2.0);
    assert_eq!(slow.gspeed2, 2.0);
    let mut still = timed(0.0);
    let mut same_time = || 1000.0;
    assert_eq!(get_fps(&mut still, &mut same_time), Some(()));
    assert_eq!(still.gspeed, 0.01);
    assert_eq!(still.gspeed2, 0.01);
}

/// In a lagging multiplayer match `gspeed2` nearly stops, and the caps
/// are 4 and 2.
#[test]
fn multiplayer_lag() {
    let mut state = State {
        mp_mode: true,
        frame_rate: FrameRate {
            inlag: true,
            ..FrameRate::default()
        },
        ..timed(0.0)
    };
    let mut long_frame = || 1000.0 + 10_000.0;
    assert_eq!(get_fps(&mut state, &mut long_frame), Some(()));
    assert_eq!(state.gspeed, 4.0);
    assert_eq!(state.gspeed2, 2.0 * 0.0001);
}

/// A NaN speed throws.
#[test]
fn a_nan_speed_throws() {
    let mut state = timed(f64::NAN);
    let mut clock = || 1050.0;
    assert_eq!(get_fps(&mut state, &mut clock), None);
}

/// The edges fade with five clips in mode 2 and leave `i4` at 5; a
/// multiplayer player waiting to spawn has no health; the first frame
/// ends and the speeds are taken.
#[test]
fn the_world_step_ends() {
    let mut state = State {
        playerstotal: 1.0,
        mp_mode: true,
        spawn: true,
        firstframe: true,
        death_cam: -1.0,
        ..timed(1.0)
    };
    state.hurt_feedback.psychoblood_mode = 2.0;
    let mut world = World {
        mens: vec![Player {
            hea: 50.0,
            hmax: 100.0,
            ..Player::default()
        }],
        ..World::default()
    };
    let mut events = Events::default();
    let mut clock = || 1050.0;
    assert_eq!(
        end_world_step(&mut state, &mut world, &mut events, &mut clock),
        Some(())
    );
    assert_eq!(state.i4, 5.0);
    let fade = events.0.iter().find_map(|event| match event {
        Event::FadeScreenEdges(fade) => Some(*fade),
        _ => None,
    });
    assert_eq!(fade.map(|found| found.count), Some(5.0));
    assert_eq!(
        fade.and_then(|found| found.player),
        Some((50.0, 100.0, false))
    );
    assert_eq!(fade.map(|found| found.watches_another), Some(true));
    assert_eq!(world.mens.first().map(|player| player.hea), Some(0.0));
    assert!(!state.firstframe);
    assert_eq!(state.fps_now, 1050.0);
}
