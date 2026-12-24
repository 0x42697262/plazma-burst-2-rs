//! Hand-built checks of the crosshair (frame2.js:41654–41697) and the
//! simulation timer (41628–41650); `replay_cursor_and_tooltips` in
//! `tests/replay_frame.rs` replays the crosshair against captures. Each
//! expected value is the original's arithmetic written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    reason = "Hand-built states compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Player, State, Subject};
use pb2_game::crosshair::update_crosshair;
use pb2_game::frame_tail::{measure_simulation, show_my_player};
use pb2_game::integration::Gun;

fn aiming(curwea: f64) -> (State, World) {
    let mut state = State::default();
    state.crosshair.current_frame = 7.0;
    let mut gun = Gun {
        av: 0.3,
        ..Gun::default()
    };
    gun.clip.stat_averange_min = 0.1;
    gun.clip.stat_averange_max = 0.5;
    gun.clip.stat_cursor = 1.0;
    let world = World {
        mens: vec![Player {
            curwea,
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
        guns: vec![gun],
        ..World::default()
    };
    (state, world)
}

/// A gun with `stat_cursor` 1 shows the third line, frame 8 of the
/// cursor's clip, through `ch3`'s setter (ui.js:540); its spread above the
/// least, times 4, is `xx`, which fades the lines to `0.5/(xx+1)` and is
/// kept at most 1 for the size `xx*xx+0.5`.
#[test]
fn the_gun_sets_the_lines() {
    let (mut state, world) = aiming(0.0);
    assert_eq!(update_crosshair(&mut state, &world), Some(true));
    let spread = (0.3 - 0.1) * 4.0;
    assert_eq!(state.mc2, Some(Subject::Gun(0)));
    assert_eq!(state.crosshair.sprite.current_frame, 8.0);
    assert!(!state.crosshair.lines[1].visible);
    assert_eq!(state.crosshair.lines[1].alpha, 0.5 / (spread + 1.0));
    assert_eq!(state.crosshair.sprite.alpha, 0.5 / (spread + 1.0));
    let kept = if spread > 1.0 {
        1.0
    } else {
        spread
    };
    assert_eq!(state.xx, kept);
    assert_eq!(state.crosshair.lines[3].scale_y, kept * kept + 0.5);
    assert_eq!(state.crosshair.lines[0].scale_y, 1.0);
    assert_eq!(state.crosshair.sprite.scale_x, kept * kept + 0.5);
    assert_eq!(state.crosshair.sprite.scale_y, kept * kept + 0.5);
}

/// Without a gun the fourth line shows, opaque at size 0.5; with the
/// cursor on another frame nothing changes.
#[test]
fn no_gun_and_no_aim() {
    let (mut state, world) = aiming(-1.0);
    assert_eq!(update_crosshair(&mut state, &world), Some(true));
    assert_eq!(state.crosshair.sprite.current_frame, 7.0);
    assert!(!state.crosshair.lines[1].visible);
    assert_eq!(state.crosshair.sprite.alpha, 1.0);
    assert_eq!(state.crosshair.lines[1].scale_x, 0.5);
    let (mut idle, world) = aiming(0.0);
    idle.crosshair.current_frame = 1.0;
    assert_eq!(update_crosshair(&mut idle, &world), Some(false));
    assert_eq!(idle.mc2, None);
}

/// While the cursor aims, a missing local player or gun throws
/// (frame2.js:41656, 41659).
#[test]
fn a_missing_player_or_gun_throws() {
    let (mut state, mut world) = aiming(3.0);
    assert_eq!(update_crosshair(&mut state, &world), None);
    world.mens.clear();
    assert_eq!(update_crosshair(&mut state, &world), None);
}

/// The simulation took `c_sim_rt` milliseconds; with the frame time
/// `c_sim_rt2` above 40 the simulation is behind; the white flash fades
/// by 0.05 and hides at 0; `xx` is 0.
#[test]
fn the_simulation_is_timed() {
    let mut state = State {
        c_sim_rt: 1000.0,
        c_sim_rt2: 30.0,
        whitness_alpha: 0.5,
        whitness_visible: true,
        xx: 3.0,
        ..State::default()
    };
    let mut times = [1012.0, 1013.0].into_iter();
    let mut clock = || times.next().unwrap_or(0.0);
    measure_simulation(&mut state, &mut clock);
    assert_eq!(state.c_sim_rt, 12.0);
    assert!(state.c_sim_stress);
    assert_eq!(state.c_sim_rt2, 1013.0);
    assert_eq!(state.whitness_alpha, 0.5 - 0.05);
    assert_eq!(state.xx, 0.0);
    state.whitness_alpha = 0.0;
    let mut late = || 2000.0;
    measure_simulation(&mut state, &mut late);
    assert!(!state.whitness_visible);
}

/// In multiplayer the local player is used, shown, opaque unless a
/// living ghost, and its `deadtim` is 0.
#[test]
fn the_multiplayer_player_is_shown() {
    let state = State {
        mp_mode: true,
        ..State::default()
    };
    let mut world = World {
        mens: vec![Player {
            is_ghost: true,
            deadtim: 9.0,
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
    assert_eq!(show_my_player(&state, &mut world), Some(()));
    let shown = world
        .mens
        .first()
        .map(|player| (player.io, player.visible, player.alpha, player.deadtim));
    assert_eq!(shown, Some((true, true, 0.5, 0.0)));
    world.mens.clear();
    assert_eq!(show_my_player(&state, &mut world), None);
}
