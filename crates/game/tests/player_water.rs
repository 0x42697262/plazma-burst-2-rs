//! Water, facing and aim of `PlayerLogic` on worlds built by hand: the
//! finished scene captures have no water (the pool scene is still being
//! captured), so these pin the water's writes, its damage, the pain
//! reaction one tick in twenty and the screen edges of the local player,
//! worked out by hand from the original's statements.
#![cfg(feature = "physics")]
#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::atom::{Atoms, World};
use pb2_game::contact::{Event, Events, Hit, Player, State};
use pb2_game::integration::Water;
use pb2_game::last_shot_by_gun::LastShotByGun;
use pb2_game::map_load::level::ClipRef;
use pb2_game::script_value::ScriptValue;
use pb2_game::water::update_water_and_aim;
use pb2_js_number::js_atan2;
use std::collections::VecDeque;

/// Body atom 0 at (0, 20), toe atom 1 at (50, 60).
fn world() -> World {
    World {
        atoms: Atoms {
            ax: vec![0.0, 50.0],
            ay: vec![20.0, 60.0],
            atox: vec![0.0, 0.0],
            atoy: vec![0.0, 0.0],
            ..Atoms::default()
        },
        mens: vec![Player {
            io: true,
            isplayer: true,
            hea: 100.0,
            hmax: 100.0,
            incar: -1.0,
            stability: 1.0,
            scale: pb2_game::level_variables::VariableValue::Number(1.0),
            b_body: Some(0.0),
            b_toe: Some(1.0),
            tarx: 100.0,
            tary: 30.0,
            side: -1.0,
            regentim: 5.0,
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
        water: Water {
            wax: vec![0.0].into(),
            way: vec![50.0].into(),
            waw: vec![100.0],
            wah: vec![100.0],
            wa_friction: vec![ScriptValue::Number(0.5)],
            wadamage: vec![2.0].into(),
        },
        ..World::default()
    }
}

fn state(draw: f64) -> State {
    let mut state = State {
        mc: ClipRef::Character(0),
        thispulspeed: 1.0,
        sitmax: 14.0,
        watertotal: 1.0,
        body_hit: 3.0,
        dying_after: -1000.0,
        draws: VecDeque::from([draw]),
        ..State::default()
    };
    state.spatial.near_box_bsp_stepsize = 100.0;
    state
}

#[test]
fn acid_water_hurts_and_shows_the_screen_edges() {
    let mut state = state(0.5);
    let mut world = world();
    let mut events = Events::default();
    let mut water_friction = ScriptValue::Undefined;
    let result = update_water_and_aim(
        &mut state,
        &mut world,
        &mut events,
        0.0,
        &|| 0.0,
        &mut water_friction,
    );
    assert_eq!(result, Some(()));
    let mover = &world.mens[0];
    assert!(mover.inwater);
    assert!(mover.stand);
    assert_eq!(water_friction, ScriptValue::Number(0.5));
    assert_eq!(mover.stability, -0.1);
    assert_eq!(mover.hea, 98.0);
    assert_eq!(mover.lastshot, Hit::Number(3.0));
    assert_eq!(mover.lastshotbygun, LastShotByGun::Number(-14.0));
    assert_eq!(mover.regentim, 0.0);
    assert_eq!(mover.side, 1.0);
    assert_eq!(mover.ang, js_atan2(100.0, 10.0));
    assert_eq!(state.i2, 1.0);
    assert!(state.draws.is_empty());
    assert_eq!(
        events.0,
        vec![
            Event::HurtMyPlayer(-1.0, 0.0, 0.5),
            Event::HurtMyPlayer(1.0, 0.0, 0.5),
            Event::HurtMyPlayer(0.0, -1.0, 0.5),
            Event::HurtMyPlayer(0.0, 1.0, 0.5),
        ]
    );
}

/// A draw above 0.95 runs `hurt` before the screen edges; in water it
/// tries a bubble at the head (`effect`, kind 2), which the screen of
/// scale 0 never shows, and then breaks no limb (`hurt_nopain`, with limb
/// breaking off).
#[test]
fn a_high_draw_hurts_before_the_screen_edges() {
    let mut state = state(0.96);
    let mut world = world();
    world.mens[0].b_head_start = Some(0.0);
    let mut events = Events::default();
    let mut water_friction = ScriptValue::Undefined;
    let result = update_water_and_aim(
        &mut state,
        &mut world,
        &mut events,
        0.0,
        &|| 0.0,
        &mut water_friction,
    );
    assert_eq!(result, Some(()));
    assert_eq!(
        events.0,
        vec![
            Event::HurtMyPlayer(-1.0, 0.0, 0.5),
            Event::HurtMyPlayer(1.0, 0.0, 0.5),
            Event::HurtMyPlayer(0.0, -1.0, 0.5),
            Event::HurtMyPlayer(0.0, 1.0, 0.5),
        ]
    );
}

/// Out of the water: friction `true`, no draw, and a player faces its aim
/// only above stability -0.1.
#[test]
fn dry_characters_keep_their_friction_true() {
    let mut state = state(0.5);
    let mut world = world();
    world.atoms.ay[1] = 500.0;
    world.mens[0].stability = -0.1;
    let mut events = Events::default();
    let mut water_friction = ScriptValue::Undefined;
    let result = update_water_and_aim(
        &mut state,
        &mut world,
        &mut events,
        0.0,
        &|| 0.0,
        &mut water_friction,
    );
    assert_eq!(result, Some(()));
    assert_eq!(water_friction, ScriptValue::Boolean(true));
    assert!(!world.mens[0].inwater);
    assert_eq!(world.mens[0].side, -1.0);
    assert_eq!(state.draws.len(), 1);
    assert!(events.0.is_empty());
}

/// A remote player's aim adds its network offset; the wall test from the
/// `b_p2` a character lacks never fails, so the offset stays.
#[test]
fn a_remote_player_aims_with_its_offset() {
    let mut state = state(0.5);
    state.mp_myid = 1.0;
    state.boxestotal = 1.0;
    state.spatial.boxx = vec![-1000.0];
    state.spatial.boxy = vec![-1000.0];
    state.spatial.boxw = vec![2000.0];
    state.spatial.boxh = vec![2000.0];
    let mut world = world();
    world.atoms.ay[1] = 500.0;
    world.mens[0].mp_offset_x = 3.0;
    world.mens[0].mp_offset_y = 4.0;
    let mut events = Events::default();
    let mut water_friction = ScriptValue::Undefined;
    let result = update_water_and_aim(
        &mut state,
        &mut world,
        &mut events,
        0.0,
        &|| 0.0,
        &mut water_friction,
    );
    assert_eq!(result, Some(()));
    let mover = &world.mens[0];
    assert_eq!((mover.mp_offset_x, mover.mp_offset_y), (3.0, 4.0));
    assert_eq!(mover.ang, js_atan2(100.0 + 3.0, 10.0 + 4.0));
}
