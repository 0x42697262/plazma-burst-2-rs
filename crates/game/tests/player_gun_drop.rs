//! The part of `player_logic` before a shot (frame2.js:35427–35509): the
//! gun drop with `ignore_gun_pick_temp` and the sword's recovery, on
//! worlds built by hand. No player snapshot drops a gun, so these pin the
//! order of writes.
#![cfg(feature = "physics")]
#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::atom::{Atoms, World};
use pb2_game::contact::{Event, Events, Player, State, Subject};
use pb2_game::gun_drop::IgnoredGunPick;
use pb2_game::integration::Gun;
use pb2_game::player_logic::player_logic;
use pb2_game::script_value::ScriptValue;

/// Character atoms 0 to 7, gun atoms 8 and 9.
const ATOMS: usize = 10;

fn character() -> Player {
    Player {
        io: true,
        isplayer: true,
        hea: 100.0,
        hmax: 100.0,
        incar: -1.0,
        hunt: -1.0,
        curwea: 0.0,
        can_drop_guns: true,
        stability: 1.0,
        sword_spam_strength: 0.5,
        side: -1.0,
        ang: 0.25,
        mp_must_shoot_once: ScriptValue::Undefined,
        b_toe: Some(1.0),
        b_leg1: Some(2.0),
        b_leg2: Some(3.0),
        b_arm1: Some(4.0),
        b_arm2: Some(5.0),
        b_head_start: Some(6.0),
        b_head_end: Some(7.0),
        b_body: Some(0.0),
        b_brk1: Some(0.0),
        b_brk2: Some(0.0),
        ..Player::default()
    }
}

fn world() -> World {
    let numbers: Vec<f64> = (0..ATOMS)
        .map(|index| f64::from(u32::try_from(index).unwrap_or_default()))
        .collect();
    World {
        atoms: Atoms {
            ax: numbers.clone(),
            ay: numbers.clone(),
            atox: numbers.clone(),
            atoy: numbers,
            aio: vec![ScriptValue::Boolean(false); ATOMS],
            atim: vec![ScriptValue::Number(9.0); ATOMS],
            ..Atoms::default()
        },
        mens: vec![character()],
        guns: vec![Gun {
            picken_by: 0.0,
            b_p1: Some(8.0),
            b_p2: Some(9.0),
            idd: 4.0,
            ..Gun::default()
        }],
        ..World::default()
    }
}

fn state() -> State {
    State {
        playerstotal: 1.0,
        gspeed: 1.0,
        gspeed2: 1.0,
        global_regen_delay: 1.0,
        thispulspeed: 1.0,
        render_min_x: -1000.0,
        render_max_x: 1000.0,
        render_min_y: -1000.0,
        render_max_y: 1000.0,
        g_minx: -1000.0,
        g_maxx: 1000.0,
        g_miny: -1000.0,
        g_maxy: 1000.0,
        key_grab: true,
        mc2: Some(Subject::Gun(0)),
        draws: [0.5].into(),
        ..State::default()
    }
}

#[test]
fn the_drop_key_throws_the_gun_along_the_aim() {
    let mut world = world();
    let mut state = state();
    let mut events = Events::default();
    assert_eq!(
        player_logic(
            &mut state,
            &mut world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut events,
            &|| 2500.0,
            2500.0
        ),
        Some(())
    );
    let atoms = &world.atoms;
    let push = (0.25_f64.sin() * 7.0, 0.25_f64.cos() * 7.0 - 2.0);
    assert_eq!(atoms.atox[8], 8.0 + push.0);
    assert_eq!(atoms.atoy[8], 8.0 + push.1);
    assert_eq!(atoms.atox[9], 9.0 + 0.25_f64.sin() * 1.0);
    assert_eq!(atoms.atoy[9], 9.0 + (0.25_f64.cos() * 1.0 + 2.0));
    assert_eq!((atoms.ax[8], atoms.ax[9]), (-12.0, -11.0));
    assert_eq!(atoms.aio[8], ScriptValue::Boolean(true));
    assert_eq!(atoms.atim[9], ScriptValue::Number(0.0));
    assert_eq!(world.guns[0].picken_by, -1.0);
    assert_eq!(world.mens[0].curwea, -1.0);
    assert_eq!(
        world.mens[0].wep_pause,
        1.0 - 0.4,
        "changed_gun sets 1, the fire block (35909-35910) runs it down"
    );
    assert_eq!(
        state.temp_ignore_gun_pick,
        vec![IgnoredGunPick {
            gun: 0,
            timer: 2500.0
        }]
    );
    assert_eq!(
        events.0.first(),
        Some(&Event::SendThrowGun(
            4.0,
            [
                -12.0,
                8.0,
                (8.0 + push.0) * 5.0,
                (8.0 + push.1) * 5.0,
                -11.0,
                9.0,
                (9.0 + 0.25_f64.sin()) * 5.0,
                (9.0 + (0.25_f64.cos() + 2.0)) * 5.0,
            ]
        ))
    );
    assert_eq!(events.0.get(1), Some(&Event::UpdateWeps));
}

#[test]
fn cut_arms_drop_the_gun_without_a_throw() {
    let mut world = world();
    world.mens[0].brk_arms = true;
    let mut state = state();
    state.key_grab = false;
    let mut events = Events::default();
    assert_eq!(
        player_logic(
            &mut state,
            &mut world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut events,
            &|| 0.0,
            0.0
        ),
        Some(())
    );
    assert_eq!(world.atoms.atox[8], 8.0);
    assert_eq!(world.mens[0].curwea, -1.0);
    assert!(state.temp_ignore_gun_pick.is_empty());
    assert!(
        !events
            .0
            .iter()
            .any(|event| matches!(event, Event::SendThrowGun(..)))
    );
    assert_eq!(world.mens[0].sword_spam_strength, 0.5);
}

#[test]
fn an_unknown_mc2_throws_before_the_drop() {
    let mut world = world();
    let mut state = state();
    state.mc2 = None;
    let mut events = Events::default();
    assert_eq!(
        player_logic(
            &mut state,
            &mut world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut events,
            &|| 0.0,
            0.0
        ),
        None
    );
}

#[test]
fn a_teammate_in_mc2_needs_the_gun_to_be_held_by_the_local_player() {
    let mut world = world();
    world.mens[0].isplayer = true;
    world.guns[0].picken_by = 3.0;
    let mut state = state();
    state.mc2 = Some(Subject::Character(0));
    state.mp_mode = true;
    state.draws = [].into();
    let mut events = Events::default();
    assert_eq!(
        player_logic(
            &mut state,
            &mut world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut events,
            &|| 0.0,
            0.0
        ),
        Some(())
    );
    assert_eq!(world.mens[0].curwea, 0.0);
}

#[test]
fn the_sword_recovers_and_an_announced_shot_fires() {
    let mut world = world();
    world.mens[0].mp_must_shoot_once = ScriptValue::Number(1600.0);
    let mut state = state();
    state.key_grab = false;
    let mut events = Events::default();
    assert_eq!(
        player_logic(
            &mut state,
            &mut world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut events,
            &|| 2000.0,
            2000.0
        ),
        Some(())
    );
    assert_eq!(world.mens[0].sword_spam_strength, 1.0);
    assert!(world.mens[0].act_fire);
    world.mens[0].sword_spam_strength = 0.5;
    state.mp_mode = true;
    state.mc2 = None;
    assert_eq!(
        player_logic(
            &mut state,
            &mut world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut events,
            &|| 2200.0,
            2200.0
        ),
        Some(())
    );
    assert_eq!(world.mens[0].sword_spam_strength, 0.5 + 1.0 * 0.3);
    assert!(!world.mens[0].act_fire);
}
