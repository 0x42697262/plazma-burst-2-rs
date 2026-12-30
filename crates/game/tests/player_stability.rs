//! Stability of `PlayerLogic` on worlds built by hand, for the branches
//! no finished scene capture reaches: the fall key in multiplayer's
//! second game mode and match state, a character under network control or
//! of another player, and a dying fallen character.
#![cfg(feature = "physics")]
#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::atom::{Atoms, World};
use pb2_game::contact::{Player, State};
use pb2_game::map_load::level::ClipRef;
use pb2_game::script_value::ScriptValue;
use pb2_game::stability::update_stability;
use pb2_js_number::{js_atan2, js_cos, js_sin};
use std::f64::consts::PI;

/// A value of `xx` no statement of the block produces.
const UNTOUCHED: f64 = 9.0;

/// Character 0 with atoms 0 to 7 (body, toe, legs, arms, head).
fn character(stability: f64) -> Player {
    Player {
        io: true,
        isplayer: true,
        hea: 100.0,
        stability,
        mobility: 1.0,
        incar: -1.0,
        b_body: Some(0.0),
        b_toe: Some(1.0),
        b_leg1: Some(2.0),
        b_leg2: Some(3.0),
        b_arm1: Some(4.0),
        b_arm2: Some(5.0),
        b_head_start: Some(6.0),
        b_head_end: Some(7.0),
        b_brk1: Some(0.0),
        b_brk2: Some(0.0),
        ..Player::default()
    }
}

/// The atoms of a character lying 5 units above a floor box that spans
/// (-1000, 0) to, still, of radius 2.
fn world(player: Player) -> World {
    let horizontal = vec![0.0, 20.0, 15.0, 18.0, -5.0, -8.0, -20.0, -25.0];
    World {
        atoms: Atoms {
            ax: horizontal,
            ay: vec![-5.0; 8],
            atox: vec![0.0; 8],
            atoy: vec![0.0; 8],
            arad: vec![2.0; 8],
            aio: vec![ScriptValue::Boolean(true); 8],
            ..Atoms::default()
        },
        mens: vec![player],
        ..World::default()
    }
}

fn state() -> State {
    let mut state = State {
        mc: ClipRef::Character(0),
        mp_myid: 0.0,
        playerstotal: 1.0,
        thispulspeed: 1.0,
        gspeed: 1.0,
        xx: UNTOUCHED,
        boxestotal: 1.0,
        ..State::default()
    };
    state.spatial.boxx = vec![-1000.0];
    state.spatial.boxy = vec![0.0];
    state.spatial.boxw = vec![2000.0];
    state.spatial.boxh = vec![100.0];
    state.spatial.near_box_bsp_left = -1000.0;
    state.spatial.near_box_bsp_top = -1000.0;
    state.spatial.near_box_bsp_stepsize = 10000.0;
    state.spatial.near_box_bsp_width = 1.0;
    state.spatial.near_box_bsp_height = 1.0;
    state.spatial.near_box_bsp = vec![vec![vec![0]]];
    state
}

/// In multiplayer's second game mode during match state 2 the fall key is
/// copied but throws nobody down; elsewhere it does, rolling the head and
/// body one way and the legs the other with the movement key.
#[test]
fn the_fall_key_is_ignored_in_the_second_mode_and_match_state() {
    let mut player = character(1.0);
    player.act_movex = 1.0;
    let mut held = world(player.clone());
    let mut state = state();
    state.key_fall = true;
    state.mp_mode = true;
    state.game_mode = 2.0;
    state.mp_mode = true;
    state.multiplayer.match_details = Some(pb2_game::multiplayer::MatchDetails {
        fields: vec![(
            String::from("coop_state"),
            pb2_game::map_load::first_pass::skin_properties::SkinValue::Number(2.0),
        )],
    });
    assert_eq!(update_stability(&mut state, &mut held, 0.0), Some(()));
    assert!(held.mens[0].key_fall);
    assert_eq!(held.mens[0].stability, 1.0);
    assert_eq!(state.xx, UNTOUCHED);
    assert!(held.atoms.atox.iter().all(|speed| *speed == 0.0));

    let mut world = world(player);
    state.game_mode = 1.0;
    assert_eq!(update_stability(&mut state, &mut world, 0.0), Some(()));
    let angle = js_atan2(20.0, 0.0) + PI / 2.0;
    assert_eq!(world.mens[0].stability, -0.1);
    assert_eq!(state.xx, 2.0, "the fallen branch sets xx after the roll");
    let roll_horizontal = js_sin(angle) / 4.0;
    let roll_vertical = js_cos(angle) / 4.0;
    assert_eq!(world.atoms.atox[6], roll_horizontal);
    assert_eq!(world.atoms.atoy[7], roll_vertical);
    assert_eq!(world.atoms.atox[0], roll_horizontal + 0.5);
    assert_eq!(world.atoms.atoy[0], roll_vertical);
    for leg in [1, 2, 3] {
        assert_eq!(world.atoms.atox[leg], -roll_horizontal);
        assert_eq!(world.atoms.atoy[leg], -roll_vertical);
    }
    assert_eq!(world.atoms.atoy[4], 0.0, "held down, it does not get up");
}

/// A fallen local player under network control gains no stability but
/// crouches on the floor and is lifted off it.
#[test]
fn a_character_under_network_control_crouches_without_gaining() {
    let mut player = character(-0.3);
    player.mp_controlled = true;
    let mut world = world(player);
    let mut state = state();
    state.mp_mode = true;
    assert_eq!(update_stability(&mut state, &mut world, 0.0), Some(()));
    let mover = &world.mens[0];
    assert_eq!(state.xx, 2.0, "legs level with the body");
    assert_eq!(mover.stability, -0.3);
    assert_eq!(mover.sit, 1.0);
    let atoms = &world.atoms;
    assert_eq!(
        atoms.atoy,
        vec![-0.5, -0.5, 0.5, 0.5, -1.0, 1.0, -1.0, -1.0]
    );
    assert_eq!(atoms.atox, vec![0.0, 0.0, -0.3, 0.3, 0.0, 0.0, 0.0, 0.0]);
}

/// Another player's character in multiplayer regains stability while
/// still, but only the local simulation tests the floor to crouch.
#[test]
fn another_players_character_skips_the_floor_traces() {
    let mut world = world(character(-0.3));
    let mut state = state();
    state.mp_mode = true;
    state.mp_myid = 1.0;
    world.mens.push(character(1.0));
    assert_eq!(update_stability(&mut state, &mut world, 0.0), Some(()));
    let mover = &world.mens[0];
    assert_eq!(mover.stability, -0.3 + 0.02);
    assert_eq!(mover.sit, 0.0);
    assert_eq!(world.atoms.atoy[4], -1.0, "lifted off the box");
}

/// A dying fallen character sets the recovery factor and nothing more,
/// and its stability is clamped to -0.5.
#[test]
fn a_dying_character_does_not_get_up() {
    let mut player = character(-0.8);
    player.dying = true;
    let mut world = world(player);
    let mut state = state();
    assert_eq!(update_stability(&mut state, &mut world, 0.0), Some(()));
    assert_eq!(state.xx, 2.0);
    assert_eq!(world.mens[0].stability, -0.5);
    assert_eq!(world.mens[0].sit, 0.0);
    assert!(world.atoms.atoy.iter().all(|speed| *speed == 0.0));
}
