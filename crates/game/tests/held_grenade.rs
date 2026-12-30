//! Hand-built checks of the local player's grenade throw, which no
//! captured scene starts: `replay_held_grenade` covers the block with
//! no throw running. Each expected value is the original's arithmetic
//! written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    reason = "Hand-built worlds compared exactly as the original computes"
)]

use core::f64::consts::PI;
use pb2_game::atom::{Atoms, World};
use pb2_game::atom_life::Special;
use pb2_game::contact::{Event, Events, Player, State};
use pb2_game::held_grenade::{HeldGrenade, update_held_grenade};
use pb2_game::integration::{Gun, GunClip, PlainObject};
use pb2_game::map_load::level::ClipRef;
use pb2_game::script_value::ScriptValue;

/// The clock, which a single-player grenade swing never reads (it reads
/// it only to send a multiplayer projectile's removal).
const NO_TIME: f64 = f64::NAN;

fn throwing(phase: f64) -> State {
    State {
        gunstotal: 2.0,
        held_grenade: HeldGrenade {
            mini_scenario_cur: 0.0,
            mini_scenario_phase: phase,
            pressed_grenade_kind: 2.0,
        },
        ..State::default()
    }
}

fn grenade(nadekind: f64) -> Gun {
    Gun {
        io: true,
        picken_by: 0.0,
        wep: -2.0,
        clip: GunClip {
            nadekind,
            ..GunClip::default()
        },
        ..Gun::default()
    }
}

/// In single player phase 0 takes the frag grenade among the player's
/// guns: its slot becomes a plain object, the loop leaves `i2` one past
/// `gunstotal`, and the phase moves on.
#[test]
fn phase_zero_takes_a_grenade_gun() {
    let mut state = throwing(0.0);
    let mut world = World {
        mens: vec![Player::default()],
        guns: vec![grenade(2.0), grenade(1.0)],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        update_held_grenade(&mut state, &mut world, &mut events, &|| NO_TIME),
        Some(())
    );
    assert_eq!(state.i3, 1.0);
    assert_eq!(state.mc, ClipRef::Character(0));
    assert!(!state.ok);
    assert_eq!(state.i2, 3.0);
    assert!(world.guns.first().is_some_and(|gun| gun.io));
    let taken = world.guns.get(1).cloned().unwrap_or_default();
    assert!(!taken.io);
    assert_eq!(taken.plain_object, Some(PlainObject::default()));
    assert!(events.0.contains(&Event::RemoveGunClip(1.0)));
    assert!(events.0.contains(&Event::UpdateWeps));
    assert_eq!(state.held_grenade.mini_scenario_cur, 0.0);
    assert_eq!(state.held_grenade.mini_scenario_phase, 1.0);
}

/// With no grenade to take the throw ends: the phase is reset to 0 and
/// then counted up once more.
#[test]
fn phase_zero_without_a_grenade_ends() {
    let mut state = throwing(0.0);
    let mut world = World {
        mens: vec![Player::default()],
        guns: vec![grenade(2.0), grenade(3.0)],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        update_held_grenade(&mut state, &mut world, &mut events, &|| NO_TIME),
        Some(())
    );
    assert!(state.ok);
    assert_eq!(state.i2, 2.0);
    assert_eq!(state.held_grenade.mini_scenario_cur, -1.0);
    assert_eq!(state.held_grenade.mini_scenario_phase, 1.0);
}

/// In multiplayer below netcode 3 the kind is the assigned special's; the
/// gun fades out and the frag count drops too, so the throw goes on.
#[test]
fn multiplayer_takes_the_special_kind() {
    let mut state = State {
        mp_mode: true,
        multiplayer: pb2_game::multiplayer::Multiplayer {
            match_details: Some(pb2_game::multiplayer::MatchDetails {
                fields: vec![(
                    String::from("netcode"),
                    pb2_game::map_load::first_pass::skin_properties::SkinValue::Number(2.0),
                )],
            }),
            ..pb2_game::multiplayer::Multiplayer::default()
        },
        grenades_total: 2.0,
        ..throwing(0.0)
    };
    let mut world = World {
        mens: vec![Player::default()],
        guns: vec![grenade(1.0), grenade(1.0)],
        mp_myspecials: vec![Some(Special {
            nadekind: 1.0,
            ..Special::default()
        })],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        update_held_grenade(&mut state, &mut world, &mut events, &|| NO_TIME),
        Some(())
    );
    assert_eq!(state.i3, 1.0);
    let faded = world.guns.first().cloned().unwrap_or_default();
    assert!(!faded.io);
    assert_eq!(faded.plain_object, None);
    assert_eq!(faded.clip.alpha, 0.0);
    assert!(world.guns.get(1).is_some_and(|gun| gun.io));
    assert_eq!(state.grenades_total, 1.0);
    assert_eq!(state.held_grenade.mini_scenario_cur, 0.0);
}

/// From netcode 3 the kind is the pressed key's.
#[test]
fn netcode_three_takes_the_pressed_kind() {
    let mut state = State {
        mp_mode: true,
        multiplayer: pb2_game::multiplayer::Multiplayer {
            match_details: Some(pb2_game::multiplayer::MatchDetails {
                fields: vec![(
                    String::from("netcode"),
                    pb2_game::map_load::first_pass::skin_properties::SkinValue::Number(3.0),
                )],
            }),
            ..pb2_game::multiplayer::Multiplayer::default()
        },
        grenades_port_total: 1.0,
        ..throwing(0.0)
    };
    let mut world = World {
        mens: vec![Player::default()],
        ..World::default()
    };
    state.gunstotal = 0.0;
    let mut events = Events::default();
    assert_eq!(
        update_held_grenade(&mut state, &mut world, &mut events, &|| NO_TIME),
        Some(())
    );
    assert_eq!(state.i3, 2.0);
    assert_eq!(state.grenades_port_total, 0.0);
}

/// Phase 7 lets go: the grenade's atom gets the body's speed plus 15
/// along the aim and wakes up.
#[test]
fn phase_seven_releases_the_grenade() {
    let mut state = throwing(7.0);
    let mut world = World {
        mens: vec![Player {
            b_body: Some(0.0),
            b_arm2: Some(1.0),
            arm_nade: ScriptValue::Number(1.0),
            b_toe: Some(0.0),
            b_arm1: Some(0.0),
            b_leg1: Some(0.0),
            b_leg2: Some(0.0),
            b_head_start: Some(0.0),
            b_head_end: Some(0.0),
            b_brk1: Some(0.0),
            b_brk2: Some(0.0),
            ..Player::default()
        }],
        atoms: Atoms {
            ax: vec![0.0, 0.0],
            ay: vec![0.0, 0.0],
            atox: vec![2.0, 0.0],
            atoy: vec![-3.0, 0.0],
            aio: vec![ScriptValue::Boolean(false), ScriptValue::Boolean(false)],
            atim: vec![ScriptValue::Number(5.0), ScriptValue::Number(5.0)],
            ..Atoms::default()
        },
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        update_held_grenade(&mut state, &mut world, &mut events, &|| NO_TIME),
        Some(())
    );
    let sine = pb2_js_number::js_sin(PI);
    let cosine = pb2_js_number::js_cos(PI);
    assert_eq!(state.xx, sine);
    assert_eq!(state.yy, cosine);
    assert_eq!(world.atoms.atox.get(1).copied(), Some(-sine * 15.0 + 2.0));
    assert_eq!(
        world.atoms.atoy.get(1).copied(),
        Some(-cosine * 15.0 + -3.0)
    );
    assert_eq!(
        world.atoms.aio.get(1).copied(),
        Some(ScriptValue::Boolean(true))
    );
    assert_eq!(
        world.atoms.atim.get(1).copied(),
        Some(ScriptValue::Number(0.0))
    );
    assert_eq!(state.held_grenade.mini_scenario_phase, 8.0);
}

/// After phase 15 the throw ends; a dead player's arms are left alone.
#[test]
fn phase_sixteen_ends_the_throw() {
    let mut state = throwing(16.0);
    let mut world = World {
        mens: vec![Player {
            dead: true,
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
        update_held_grenade(&mut state, &mut world, &mut events, &|| NO_TIME),
        Some(())
    );
    assert_eq!(state.held_grenade.mini_scenario_cur, -1.0);
    assert_eq!(state.held_grenade.mini_scenario_phase, 17.0);
}
