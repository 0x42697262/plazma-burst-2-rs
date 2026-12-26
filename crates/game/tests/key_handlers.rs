//! The keyboard handlers of `pb2_game::key_handlers` on a level built by
//! hand: one living local player, standing, with a pistol in weapon slot 2.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    reason = "The tests compare exact values the handlers set"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Events, Player, State};
use pb2_game::integration::Gun;
use pb2_game::key_handlers::{key_down, key_up};
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::level::Level;

/// `performance.now()` reads given to a test, a clock that stands still:
/// the trigger runner's profile adds nothing.
const STANDING_READS: usize = 64;

/// A level that plays: the local player 0 owns gun 0, of weapon slot 2.
fn level() -> (State, World, Level) {
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        system_non_stop: true,
        q_key_action: 1.0,
        weapon_slot_order: vec![0.0],
        last_gun_b4_psi: -1.0,
        gunstotal: 1.0,
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
        ..State::default()
    };
    state.held_grenade.mini_scenario_cur = -1.0;
    let mut world = World::default();
    let player = Player {
        io: true,
        hea: 100.0,
        curwea: -1.0,
        weapon_slots: [
            None,
            None,
            Some(0.0),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ],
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
    };
    world.mens.push(player);
    world.guns.push(Gun {
        io: true,
        picken_by: 0.0,
        wep: 2.0,
        ..Gun::default()
    });
    (state, world, Level::default())
}

/// The local player's current gun.
fn curwea(game: &(State, World, Level)) -> Option<f64> {
    game.1.mens.first().map(|player| player.curwea)
}

/// Press `code` with the clock at `time`.
fn press(game: &mut (State, World, Level), code: u32, time: f64) -> Option<()> {
    let (state, world, level) = game;
    let mut events = Events::default();
    key_down(
        state,
        world,
        level,
        &mut events,
        &pb2_game::chat_input::KeyPress::code(code),
        &mut || time,
    )
}

/// Release `code`.
fn release(game: &mut (State, World, Level), code: u32) -> Option<()> {
    let (state, world, level) = game;
    let mut events = Events::default();
    key_up(state, world, level, &mut events, code, &mut || 0.0)
}

/// A and Left share the movement flag and a release of either clears it,
/// as `k_up` does; Space sets the jump and its pending press.
#[test]
fn keys_write_the_original_globals() {
    let mut game = level();
    assert!(press(&mut game, 65, 0.0).is_some());
    assert!(press(&mut game, 37, 0.0).is_some());
    assert!(release(&mut game, 65).is_some());
    assert!(!game.0.key_left);
    assert!(press(&mut game, 32, 0.0).is_some());
    assert!(game.0.key_up && game.0.key_up_pending);
    assert!(press(&mut game, 88, 0.0).is_some());
    assert!(game.0.key_fall);
    assert!(release(&mut game, 88).is_some());
    assert!(!game.0.key_fall);
}

/// G starts a frag grenade throw: throw 0 at phase 0, kind 1
/// pressed, and the grenade key held.
#[test]
fn g_starts_a_grenade_throw() {
    let mut game = level();
    assert!(press(&mut game, 71, 0.0).is_some());
    assert_eq!(game.0.held_grenade.mini_scenario_cur, 0.0);
    assert_eq!(game.0.held_grenade.mini_scenario_phase, 0.0);
    assert_eq!(game.0.held_grenade.pressed_grenade_kind, 1.0);
    assert!(game.0.key_grenade);
}

/// 2 takes the slot 2 gun, Q goes back to the bare hands, 0 with bare
/// hands changes nothing, and 2 again then 0 puts the gun away and
/// remembers it.
#[test]
fn weapon_keys_switch_guns() {
    let mut game = level();
    assert!(press(&mut game, 50, 0.0).is_some());
    assert_eq!(curwea(&game), Some(0.0));
    assert_eq!(game.0.last_gun_b4_psi, -1.0);
    assert_eq!(game.0.weapon_slot_order, [2.0, 0.0]);
    assert!(press(&mut game, 81, 0.0).is_some());
    assert_eq!(curwea(&game), Some(-1.0));
    assert_eq!(game.0.weapon_slot_order, [0.0, 2.0]);
    assert!(press(&mut game, 48, 0.0).is_some());
    assert_eq!(curwea(&game), Some(-1.0));
    assert!(press(&mut game, 50, 0.0).is_some());
    assert!(press(&mut game, 48, 0.0).is_some());
    assert_eq!(curwea(&game), Some(-1.0));
    assert_eq!(game.0.last_gun_b4_psi, 0.0);
}

/// P pauses and resumes a single-player level; the resume restarts the
/// frame clock.
#[test]
fn p_pauses_and_resumes() {
    let mut game = level();
    assert!(press(&mut game, 80, 10.0).is_some());
    assert!(!game.0.system_non_stop);
    assert!(press(&mut game, 80, 25.0).is_some());
    assert!(game.0.system_non_stop);
    assert_eq!(game.0.fps_last, 25.0);
    assert_eq!(game.0.fps_now, 25.0);
}

/// A key bound to a trigger runs it: here action 19 switches trigger 0
/// itself off, and its one call is used.
#[test]
fn a_trigger_bind_runs_the_trigger() {
    let mut game = level();
    game.0.main_timeline_frame = pb2_game::main_timeline::FrameLabel::Gaming.frame();
    game.0
        .main_timeline
        .level_start
        .trigger_to_key_binds_down
        .push((
            pb2_game::main_timeline::level_start::BindKey::Code(70.0),
            pb2_game::script_value::ScriptValue::Number(0.0),
        ));
    game.1.triggers = vec![Some(pb2_game::region::Trigger {
        enabledd: true,
        maxcalls: 1.0,
        region_call_flag: None,
    })];
    game.2.triggers = vec![pb2_game::map_load::level::TriggerRecord {
        actions_total: 1.0,
        actions_target_a: vec![pb2_game::map_load::level::ActionTarget::Decoded(
            pb2_game::region::UseTarget::Index(0.0),
        )],
        actions_target_b: vec![pb2_game::map_load::level::ActionTarget::Decoded(
            pb2_game::region::UseTarget::Index(-1.0),
        )],
        actions_type: vec![19.0],
        ..pb2_game::map_load::level::TriggerRecord::default()
    }];
    assert_eq!(press(&mut game, 70, 0.0), Some(()));
    assert_eq!(
        game.1.triggers.first().cloned().flatten(),
        Some(pb2_game::region::Trigger {
            enabledd: false,
            maxcalls: 0.0,
            region_call_flag: None,
        })
    );
}
