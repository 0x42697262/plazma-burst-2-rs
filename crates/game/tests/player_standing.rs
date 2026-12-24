//! Standing of `PlayerLogic` (frame2.js:36386–36900) on worlds built by
//! hand, for the branches no finished scene capture reaches: every
//! captured map has one character, so the push between characters
//! (36414–36559) never runs; no capture is in multiplayer (the
//! `verift_mp` checks), moves faster than 20 units per tick (36572–36578),
//! walks as a robot (36816–36829), clamps the back leg in the air
//! (36865–36869) or wraps the sway (36618). The expected values are
//! worked out from the original's statements.
#![cfg(feature = "physics")]
#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::atom::{Atoms, World};
use pb2_game::contact::{Event, Events, Player, Sound, State, Subject};
use pb2_game::map_load::level::ClipRef;
use pb2_game::player_logic::Center;
use pb2_game::script_value::ScriptValue;
use pb2_game::standing::update_standing;
use pb2_js_number::{js_pow, js_sqrt};
use std::collections::VecDeque;

/// Character `index` at (`horizontal`, `vertical`), stable, alive, in
/// the air, with atoms `8*index` to `8*index+7` (body, toe, legs, arms,
/// head) around its position.
fn character(index: u8, horizontal: f64, vertical: f64) -> Player {
    let first = f64::from(index) * 8.0;
    Player {
        io: true,
        isplayer: true,
        idd: f64::from(index),
        team: f64::from(index),
        hea: 100.0,
        stability: 1.0,
        scale: 1.0,
        mobility: 1.0,
        jump_scale: 1.0,
        side: 1.0,
        position_horizontal: horizontal,
        position_vertical: vertical,
        b_body: Some(first),
        b_toe: Some(first + 1.0),
        b_leg1: Some(first + 2.0),
        b_leg2: Some(first + 3.0),
        b_arm1: Some(first + 4.0),
        b_arm2: Some(first + 5.0),
        b_head_start: Some(first + 6.0),
        b_head_end: Some(first + 7.0),
        b_brk1: Some(0.0),
        b_brk2: Some(0.0),
        ..Player::default()
    }
}

fn world(mens: Vec<Player>) -> World {
    let mut atoms = Atoms::default();
    for player in &mens {
        for offset in [-30.0, -34.0, -3.0, -3.0, -40.0, -40.0, -55.0, -60.0] {
            atoms.ax.push(player.position_horizontal);
            atoms.ay.push(player.position_vertical + offset);
            atoms.atox.push(0.0);
            atoms.atoy.push(0.0);
        }
    }
    World {
        atoms,
        mens,
        ..World::default()
    }
}

fn state(playerstotal: f64) -> State {
    State {
        mc: ClipRef::Character(0),
        mp_myid: 0.0,
        playerstotal,
        thispulspeed: 1.0,
        gspeed: 1.0,
        gspeed2: 1.0,
        gravity: 0.5,
        sitmax: 14.0,
        global_collision: true,
        normal_spine_length: 23.0,
        normal_shoulder_length: 4.0,
        ..State::default()
    }
}

fn run(state: &mut State, world: &mut World) -> Events {
    run_with_center(state, world).0
}

/// Run the block; returns its events and `PlayerLogic`'s `cx` and `cy`
/// after it.
fn run_with_center(state: &mut State, world: &mut World) -> (Events, Center) {
    let mut events = Events::default();
    let mut center = Center::default();
    assert_eq!(
        update_standing(state, world, &mut events, 0.0, &mut center),
        Some(())
    );
    (events, center)
}

/// Side by side, the horizontal distance times 2.5 exceeds the vertical
/// one: both move 15 from their middle 10 and part from their shared
/// speed (2·1 − 1·1)/2 = 0.5 by 0.1 (36441–36450).
#[test]
fn characters_side_by_side_are_pushed_apart() {
    let mut mover = character(0, 0.0, 100.0);
    mover.tox = 2.0;
    let mut other = character(1, 20.0, 100.0);
    other.tox = -1.0;
    let mut world = world(vec![mover, other]);
    let mut state = state(2.0);
    let (_, center) = run_with_center(&mut state, &mut world);
    assert_eq!(center.horizontal, ScriptValue::Number(50.0));
    assert_eq!(center.vertical, ScriptValue::Number(0.0));
    assert_eq!(state.i2, 2.0);
    assert_eq!(state.mc2, Some(Subject::Character(1)));
    assert_eq!(world.mens[0].position_horizontal, -5.0);
    assert_eq!(world.mens[1].position_horizontal, 25.0);
    assert_eq!(world.mens[0].tox, 0.4);
    assert_eq!(world.mens[1].tox, 0.6);
}

/// `mc` on the right: the other one takes the left place and the slower
/// speed (36452–36458).
#[test]
fn the_character_on_the_right_takes_the_right_place() {
    let mover = character(0, 20.0, 100.0);
    let other = character(1, 0.0, 100.0);
    let mut world = world(vec![mover, other]);
    let mut state = state(2.0);
    run(&mut state, &mut world);
    assert_eq!(world.mens[1].position_horizontal, -5.0);
    assert_eq!(world.mens[0].position_horizontal, 25.0);
    assert_eq!(world.mens[1].tox, -0.1);
    assert_eq!(world.mens[0].tox, 0.1);
}

/// Characters of team 0 do not push each other (36420).
#[test]
fn teammates_of_team_zero_pass_through() {
    let mover = character(0, 0.0, 100.0);
    let mut other = character(1, 20.0, 100.0);
    other.team = 0.0;
    let mut world = world(vec![mover, other]);
    let mut state = state(2.0);
    run(&mut state, &mut world);
    assert_eq!(world.mens[0].position_horizontal, 0.0);
    assert_eq!(world.mens[1].position_horizontal, 20.0);
    assert_eq!(state.mc2, Some(Subject::Character(1)));
}

/// `mc` falls onto the other one: both meet at the middle of their
/// heights, u = (30 − 41 + 100 − 41)/2 = 24, share the vertical speed
/// 1.5, and `mc` lands, taking a sixth of the other's speed 2 and then
/// 1.5 more (36467–36504).
#[test]
fn a_falling_character_lands_on_the_one_below() {
    let mut mover = character(0, 0.0, 30.0);
    mover.toy = 3.0;
    let mut other = character(1, 0.0, 100.0);
    other.tox = 2.0;
    let mut world = world(vec![mover, other]);
    let mut state = state(2.0);
    run(&mut state, &mut world);
    let carried = 0.0 + (2.0 / 6.0 - 0.0 * 1.0 / 6.0) * 1.0 + 0.5 * 3.0 * 1.0;
    assert_eq!(state.x4, 2.0);
    assert!(world.mens[0].stand);
    assert_eq!(world.mens[0].position_vertical, 24.0);
    assert_eq!(world.mens[1].position_vertical, 106.0);
    assert_eq!(world.mens[0].toy, 1.5);
    assert_eq!(world.mens[1].toy, 1.5);
    assert_eq!(world.mens[0].tox, carried);
}

/// The other one falls onto `mc`: it lands at u = 24 and takes `mc`'s
/// speed, `mc` drops to u + 82 (36507–36545).
#[test]
fn a_character_falling_onto_mc_lands_on_it() {
    let mover = character(0, 0.0, 100.0);
    let mut other = character(1, 0.0, 30.0);
    other.toy = 3.0;
    let mut world = world(vec![mover, other]);
    let mut state = state(2.0);
    run(&mut state, &mut world);
    assert!(world.mens[1].stand);
    assert!(!world.mens[0].stand);
    assert_eq!(world.mens[1].position_vertical, 24.0);
    assert_eq!(world.mens[0].position_vertical, 106.0);
    assert_eq!(world.mens[0].toy, 1.5);
    assert_eq!(world.mens[1].toy, 1.5);
    assert_eq!(world.mens[1].tox, 0.0);
}

/// At a squared speed above 400 the stability keeps 0.9 per tick and
/// loses 0.05 (36572–36578).
#[test]
fn a_fast_character_loses_stability() {
    let mut mover = character(0, 0.0, 100.0);
    mover.tox = 25.0;
    let mut world = world(vec![mover]);
    let mut state = state(1.0);
    run(&mut state, &mut world);
    assert_eq!(world.mens[0].stability, 1.0 * js_pow(0.9, 1.0) - 0.05);
}

/// In multiplayer the first check zeroes an atom whose position is NaN;
/// the arm is posed nowhere in this block, so it stays at 0.
#[test]
fn multiplayer_checks_zero_a_broken_atom() {
    let mut world = world(vec![character(0, 0.0, 100.0)]);
    world.atoms.ax[4] = f64::NAN;
    world.atoms.atoy[4] = 3.0;
    let mut state = state(1.0);
    state.mp_mode = true;
    run(&mut state, &mut world);
    assert_eq!(world.atoms.ax[4], 0.0);
    assert_eq!(world.atoms.ay[4], 0.0);
    assert_eq!(world.atoms.atox[4], 0.0);
    assert_eq!(world.atoms.atoy[4], 0.0);
}

/// A robot (`armored` 2) walking right past −π of its step phase plays
/// the robot step of the draw: parseInt(0.6·4) = 2 (36806–36829).
#[test]
fn a_robot_steps_with_robot_sounds() {
    let mut mover = character(0, 0.0, 100.0);
    mover.armored = 2.0;
    mover.stand = true;
    mover.act_movex = 1.0;
    mover.step_sound_phase = -3.0;
    let mut world = world(vec![mover]);
    let mut state = state(1.0);
    state.draws = VecDeque::from([0.6]);
    let events = run(&mut state, &mut world);
    assert_eq!(state.i3, 2.0);
    assert_eq!(
        world.mens[0].step_sound_phase,
        -3.0 - 0.2 * 2.0 * 1.0 / 1.0 * 1.0 + std::f64::consts::PI
    );
    assert_eq!(
        events.0,
        vec![Event::PlaySound(Sound::RoboStep3, 0.0, 100.0)]
    );
    assert!(state.draws.is_empty());
}

/// In the air at speed (14, 14) the back leg reaches u = 0.2·14·14 =
/// 39.2 sideways and v = 21 down, beyond a leg's length 31, so both are
/// scaled to it (36862–36869).
#[test]
fn the_back_leg_in_the_air_is_clamped_to_a_leg() {
    let mut mover = character(0, 0.0, 100.0);
    mover.tox = 14.0;
    mover.toy = 14.0;
    let mut world = world(vec![mover]);
    let mut state = state(1.0);
    run(&mut state, &mut world);
    let reach = (-14.0 / 1.0 * 1.0 + 14.0 / 1.0 * 3.0) * 14.0 / 1.0 * 0.1;
    let length = js_sqrt(reach * reach + 21.0 * 21.0);
    assert_eq!(state.u2, length);
    assert_eq!(state.horizontal_contact, reach / (length / 31.0));
    assert_eq!(state.vertical_contact, 21.0 / (length / 31.0));
}

/// The sway wraps at 2π (36617–36618).
#[test]
fn the_sway_wraps_at_two_pi() {
    let mut mover = character(0, 0.0, 100.0);
    mover.waiting = std::f64::consts::PI * 2.0 - 0.05;
    let mut world = world(vec![mover]);
    let mut state = state(1.0);
    run(&mut state, &mut world);
    assert_eq!(
        world.mens[0].waiting,
        std::f64::consts::PI * 2.0 - 0.05 + 0.1 - std::f64::consts::PI * 2.0
    );
}
