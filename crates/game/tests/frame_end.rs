//! Hand-built checks of `get_fps` (frame2.js:5535–5637) and the end of the
//! frame's world step (41527–41605) with the screen edges of
//! `hurt_my_player` (15586–15648). Each
//! expected value is the original's arithmetic written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    reason = "Hand-built states compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Events, Player, State};
use pb2_game::fps::{FrameRate, get_fps};
use pb2_game::frame_end::end_world_step;
use pb2_game::hurt_feedback::hurt_my_player;
use pb2_game::screen_edges::ScreenEdge;
use pb2_game::script_value::ScriptValue;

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

/// The shown edges fade with five clips in mode 2 and leave `i4` at 5;
/// a multiplayer player waiting to spawn has no health; the first frame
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
    state.screen_edges.edges[4] = ScreenEdge {
        visible: true,
        alpha: 0.9,
    };
    state.screen_edges.edges[1] = ScreenEdge {
        visible: true,
        alpha: 0.0,
    };
    let mut world = World {
        mens: vec![Player {
            hea: 50.0,
            hmax: 100.0,
            b_toe: Some(0.0),
            b_body: Some(0.0),
            b_arm1: Some(0.0),
            b_arm2: Some(0.0),
            b_leg1: Some(0.0),
            b_leg2: Some(0.0),
            b_head_start: Some(0.0),
            b_head_end: Some(0.0),
            b_brk1: Some(0.0),
            b_brk2: Some(0.0),
            ..Player::default()
        }],
        ..World::default()
    };
    let mut clock = || 1050.0;
    assert_eq!(end_world_step(&mut state, &mut world, &mut clock), Some(()));
    assert_eq!(state.i4, 5.0);
    assert_eq!(state.screen_edges.edges[4].alpha, 0.6);
    assert!(!state.screen_edges.edges[1].visible);
    assert_eq!(world.mens.first().map(|player| player.hea), Some(0.0));
    assert!(!state.firstframe);
    assert_eq!(state.fps_now, 1050.0);
}

/// Mode 2 fades quickly while the player has more than half the health:
/// `0.02*gspeed2` (frame2.js:41569–41572).
#[test]
fn a_shown_edge_fades() {
    let mut state = State {
        playerstotal: 1.0,
        ..timed(1.0)
    };
    state.hurt_feedback.psychoblood_mode = 2.0;
    state.screen_edges.edges[0] = ScreenEdge {
        visible: true,
        alpha: 0.5,
    };
    let mut world = World {
        mens: vec![Player {
            hea: 80.0,
            hmax: 100.0,
            b_toe: Some(0.0),
            b_body: Some(0.0),
            b_arm1: Some(0.0),
            b_arm2: Some(0.0),
            b_leg1: Some(0.0),
            b_leg2: Some(0.0),
            b_head_start: Some(0.0),
            b_head_end: Some(0.0),
            b_brk1: Some(0.0),
            b_brk2: Some(0.0),
            ..Player::default()
        }],
        ..World::default()
    };
    let gspeed2 = state.gspeed2;
    let mut clock = || 1050.0;
    assert_eq!(end_world_step(&mut state, &mut world, &mut clock), Some(()));
    assert_eq!(state.screen_edges.edges[0].alpha, 0.5 - 0.02 * gspeed2);
}

/// Without a character at `mp_myid`, the original reads `hea` of
/// `undefined` at a shown edge with an opacity above 0 (frame2.js:41546)
/// and throws before `get_fps`; with every edge hidden it goes on.
#[test]
fn a_missing_player_throws_at_a_shown_edge() {
    let mut state = State {
        playerstotal: 1.0,
        firstframe: true,
        mp_myid: 3.0,
        ..timed(1.0)
    };
    state.screen_edges.edges[2] = ScreenEdge {
        visible: true,
        alpha: 0.3,
    };
    let mut world = World::default();
    let mut clock = || 1050.0;
    assert_eq!(end_world_step(&mut state, &mut world, &mut clock), None);
    assert_eq!(state.i4, 2.0);
    assert!(state.firstframe);
    assert_eq!(state.fps_now, 1000.0);
    let mut hidden = State {
        playerstotal: 1.0,
        mp_myid: 3.0,
        ..timed(1.0)
    };
    assert_eq!(
        end_world_step(&mut hidden, &mut world, &mut clock),
        Some(())
    );
    assert_eq!(hidden.i4, 4.0);
    assert_eq!(hidden.fps_now, 1050.0);
}

/// A hit from the left in mode 1 fades in `pb0` by a tenth of the damage
/// and every edge by 0.015 of it, shows the four edges and leaves
/// `hurt_i4` at 4 (frame2.js:15586–15610).
#[test]
fn a_hit_shows_the_edges() {
    let mut state = State::default();
    let mut world = World {
        mens: vec![Player {
            hea: 80.0,
            hmax: 100.0,
            b_toe: Some(0.0),
            b_body: Some(0.0),
            b_arm1: Some(0.0),
            b_arm2: Some(0.0),
            b_leg1: Some(0.0),
            b_leg2: Some(0.0),
            b_head_start: Some(0.0),
            b_head_end: Some(0.0),
            b_brk1: Some(0.0),
            b_brk2: Some(0.0),
            ..Player::default()
        }],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        hurt_my_player(&mut state, &world, &mut events, (-1.0, 0.0), 2.0),
        Some(())
    );
    assert_eq!(state.screen_edges.edges[0].alpha, 2.0 * 0.1 + 2.0 * 0.015);
    assert_eq!(state.screen_edges.edges[1].alpha, 2.0 * 0.015);
    assert!(state.screen_edges.edges[3].visible);
    assert!(!state.screen_edges.edges[4].visible);
    assert_eq!(state.hurt_feedback.hurt_i4, ScriptValue::Number(4.0));
    state.hurt_feedback.psychoblood_mode = 2.0;
    state.screen_effects = true;
    assert_eq!(
        hurt_my_player(&mut state, &world, &mut events, (0.0, -1.0), 10.0),
        Some(())
    );
    assert_eq!(state.screen_edges.edges[3].alpha, 0.9);
    assert_eq!(state.screen_edges.edges[4].alpha, 10.0 * 0.015);
    assert!(state.screen_edges.edges[4].visible);
    assert_eq!(state.hurt_feedback.hurt_i4, ScriptValue::Number(5.0));
    world.mens.clear();
    assert_eq!(
        hurt_my_player(&mut state, &world, &mut events, (0.0, 1.0), 1.0),
        None
    );
}
