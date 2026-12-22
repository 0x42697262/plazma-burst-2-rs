//! Hand-built checks of `think_of_flakes` (frame2.js:5848–5981) and its
//! callees `vertical_trace` (5728–5750) and `water_trace` (5751–5762).
//! Each expected value is the original's arithmetic written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::field_reassign_with_default,
    reason = "Hand-built states set field by field and compared exactly as the original computes"
)]

use pb2_game::contact::State;
use pb2_game::flakes::{Flake, think_of_flakes, vertical_trace, water_trace};
use pb2_game::integration::Water;
use pb2_game::script_value::ScriptValue;
use pb2_game::spatial::Door;
use pb2_js_number::{js_pow, js_sin};

/// An 800 by 400 screen with `game` at (0, 0), one flake at (100, 50)
/// of depth 0.1, speed (1, 2) and scale 0.5.
fn one_flake() -> State {
    let mut state = State::default();
    state.screen_x = 800.0;
    state.screen_y = 400.0;
    state.hscreen_x = 400.0;
    state.hscreen_y = 200.0;
    state.gspeed = 1.0;
    state.gravity = 0.5;
    state.flakes_total = 1.0;
    state.flakes.flakes = vec![Flake {
        flake_horizontal: 100.0,
        flake_vertical: 50.0,
        depth: 0.1,
        alpha: 0.5,
        s_alpha: 0.5,
        visible: true,
        tox: 1.0,
        toy: 2.0,
        scale: 0.5,
        neverhit: true,
        ..Flake::default()
    }];
    state
}

#[test]
fn a_flake_moves_with_parallax_falls_slows_and_turns() {
    let mut state = one_flake();
    assert_eq!(think_of_flakes(&mut state, &Water::default()), Some(()));
    let flake = &state.flakes.flakes[0];
    assert_eq!(flake.flake_horizontal, 101.0);
    assert_eq!(flake.flake_vertical, 52.0);
    assert_eq!(flake.position_horizontal, 101.0 - (101.0 - 400.0) * 0.1);
    assert_eq!(flake.position_vertical, 52.0 - (52.0 - 200.0) * 0.1);
    assert_eq!(flake.scale_x, 0.5 * (1.0 - 0.1));
    assert_eq!(flake.scale_y, flake.scale_x);
    assert_eq!(flake.tox, js_pow(0.8, 1.0));
    assert_eq!(flake.toy, (2.0 + 0.5 * 0.5) * js_pow(0.8, 1.0));
    let turn = js_sin((52.0 + 101.0) * 0.1 * js_sin((52.0 * 0.1 + 101.0) * 0.001)) * 3.0;
    assert_eq!(flake.rotation, turn);
    assert_eq!(state.loop_index, 1.0);
}

#[test]
fn a_flake_past_the_right_edge_comes_back_over_a_box() {
    let mut state = one_flake();
    state.flakes.flakes[0].flake_horizontal = 960.0;
    state.flakes.flakes[0].tox = 0.0;
    state.draws.push_back(0.5);
    state.boxestotal = 1.0;
    state.spatial.boxx = vec![-300.0];
    state.spatial.boxw = vec![200.0];
    state.spatial.boxy = vec![0.0];
    state.spatial.boxh = vec![10.0];
    assert_eq!(think_of_flakes(&mut state, &Water::default()), Some(()));
    let flake = &state.flakes.flakes[0];
    assert_eq!(flake.flake_horizontal, 960.0 - (800.0 + 300.0));
    assert_eq!(flake.flake_vertical, 0.5 * (400.0 + 300.0) - 150.0 + 2.0);
    assert!(flake.hit);
    assert_eq!(state.flakes.vtr_i2, 0.0);
}

#[test]
fn a_flake_without_draws_throws() {
    let mut state = one_flake();
    state.flakes.flakes[0].flake_vertical = -200.0;
    assert_eq!(think_of_flakes(&mut state, &Water::default()), None);
}

#[test]
fn a_shown_flake_that_hit_fades_then_hides() {
    let mut state = one_flake();
    state.flakes.flakes[0].neverhit = false;
    state.flakes.flakes[0].hit = true;
    assert_eq!(think_of_flakes(&mut state, &Water::default()), Some(()));
    assert_eq!(state.flakes.flakes[0].alpha, 0.5 - 0.05);
    state.flakes.flakes[0].alpha = 0.0;
    assert_eq!(think_of_flakes(&mut state, &Water::default()), Some(()));
    assert!(!state.flakes.flakes[0].visible);
}

#[test]
fn a_shown_flake_in_a_door_or_water_hits() {
    let mut state = one_flake();
    state.flakes.flakes[0].neverhit = false;
    state.doorstotal = 1.0;
    state.doors = vec![Door {
        position_horizontal: 90.0,
        position_vertical: 40.0,
        width: 20.0,
        height: 20.0,
        ..Door::default()
    }];
    assert_eq!(think_of_flakes(&mut state, &Water::default()), Some(()));
    assert!(state.flakes.flakes[0].hit);

    let mut state = one_flake();
    state.flakes.flakes[0].neverhit = false;
    state.watertotal = 1.0;
    let water = Water {
        wax: vec![0.0],
        way: vec![0.0],
        waw: vec![200.0],
        wah: vec![100.0],
        wa_friction: vec![ScriptValue::Boolean(true)],
        wadamage: vec![0.0],
    };
    assert_eq!(think_of_flakes(&mut state, &water), Some(()));
    assert!(state.flakes.flakes[0].hit);
    assert_eq!(state.i2, 0.0);
}

#[test]
fn the_traces_read_boxes_doors_and_water_below_the_point() {
    let mut state = State::default();
    let water = Water {
        wax: vec![0.0],
        way: vec![100.0],
        waw: vec![50.0],
        wah: vec![10.0],
        wa_friction: vec![ScriptValue::Boolean(true)],
        wadamage: vec![0.0],
    };
    state.watertotal = 1.0;
    assert_eq!(vertical_trace(&mut state, &water, 10.0, 50.0), Some(true));
    assert_eq!(state.flakes.vtr_i2, 1.0);
    assert_eq!(vertical_trace(&mut state, &water, 10.0, 200.0), Some(false));
    assert!(!water_trace(&mut state, &water, 10.0, 200.0));
    assert!(water_trace(&mut state, &water, 10.0, 105.0));
    state.doorstotal = 1.0;
    assert_eq!(vertical_trace(&mut state, &water, 10.0, 0.0), None);
}
