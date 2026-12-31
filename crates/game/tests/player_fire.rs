//! The defibrillator, `make_dying`, `apply_lowered_hp`, the gun
//! scripts, `is_fast_firing` and the throwing quirk of the fire block, on
//! worlds built by hand. No authored scene revives a character, keeps
//! health for the server or fires a gun with a `CanShoot` script, so these
//! pin the order of writes.
#![cfg(feature = "physics")]
#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::atom::{Atoms, World};
use pb2_game::contact::{Event, Events, Player, ShotCorrection, State, VoiceList};
use pb2_game::gun_script::{CanShootScript, can_shoot};
use pb2_game::heal::{KeptHealth, apply_lowered_hp, heal_gun_applied, make_dying};
use pb2_game::integration::Gun;
use pb2_game::last_shot_by_gun::LastShotByGun;
use pb2_game::map_load::level::ClipRef;
use pb2_game::script_value::ScriptValue;
use pb2_game::shot::is_fast_firing;

/// Atoms 0 to 7 of the healer, 8 to 15 of the patient.
const ATOMS: usize = 16;

fn character(offset: f64, team: f64) -> Player {
    Player {
        io: true,
        hea: 100.0,
        hmax: 100.0,
        team,
        incar: -1.0,
        hunt: 3.0,
        stability: 1.0,
        b_body: Some(offset),
        b_toe: Some(offset + 1.0),
        b_leg1: Some(offset + 2.0),
        b_leg2: Some(offset + 3.0),
        b_arm1: Some(offset + 4.0),
        b_arm2: Some(offset + 5.0),
        b_head_start: Some(offset + 6.0),
        b_head_end: Some(offset + 7.0),
        curwea: -1.0,
        b_brk1: Some(0.0),
        b_brk2: Some(0.0),
        ..Player::default()
    }
}

fn world(patient: Player) -> World {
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
        mens: vec![character(0.0, 0.0), patient],
        ..World::default()
    }
}

fn state() -> State {
    State {
        playerstotal: 2.0,
        dying_after: 50.0,
        ..State::default()
    }
}

/// A dead, unbroken teammate stands up at its toe with 10 health times
/// the power, is no longer dead or dying, gets its name shown and its
/// body pushed up by 8 and 4, and wakes.
#[test]
fn a_dead_teammate_is_revived_at_its_toe() {
    let mut patient = character(8.0, 0.0);
    patient.hea = 0.0;
    patient.dead = true;
    patient.dying = true;
    let mut world = world(patient);
    let mut state = state();
    let mut events = Events::default();
    assert_eq!(
        heal_gun_applied(
            &mut state,
            &mut world,
            &mut events,
            1.0,
            0,
            (2.0, false, 6.0),
            &|| 500.0
        ),
        Some(())
    );
    let revived = &world.mens[1];
    assert_eq!(revived.hea, 20.0);
    assert!(!revived.dead && !revived.dying);
    assert_eq!(revived.stability, 0.01);
    assert_eq!(revived.sit, 1.0);
    assert_eq!((revived.tox, revived.toy), (9.0, 9.0));
    assert_eq!(
        (revived.position_horizontal, revived.position_vertical),
        (9.0, 9.0)
    );
    assert_eq!(revived.hunt, -1.0);
    assert_eq!(revived.wep_pause, 1.0, "changed_gun");
    assert_eq!(world.atoms.atoy[8], 8.0 - 8.0 - 4.0);
    assert_eq!(world.atoms.aio[8], ScriptValue::Boolean(true));
    assert_eq!(world.atoms.atim[8], ScriptValue::Number(0.0));
    assert!(
        matches!(
            events.0.first(),
            Some(Event::RedrawCharacter(1.0, 500.0, _))
        ),
        "{:?}",
        events.0.first()
    );
    assert_eq!(
        format!("{:?}", &events.0[1..]),
        format!(
            "{:?}",
            vec![
                Event::RedrawClipScales(1.0, f64::NAN, f64::NAN),
                Event::ShowGui(1.0)
            ]
        )
    );
}

/// Broken legs: health up to half of `hmax`, then the character starts
/// dying with a dying line.
#[test]
fn a_teammate_with_broken_legs_is_revived_dying() {
    let mut patient = character(8.0, 0.0);
    patient.hea = 0.0;
    patient.dead = true;
    patient.brk_legs = true;
    patient.voice_dying_lines = 4.0;
    let mut world = world(patient);
    let mut state = state();
    state.draws = [0.6].into();
    let mut events = Events::default();
    assert_eq!(
        heal_gun_applied(
            &mut state,
            &mut world,
            &mut events,
            1.0,
            0,
            (1.0, false, 6.0),
            &|| 500.0
        ),
        Some(())
    );
    let revived = &world.mens[1];
    assert_eq!(revived.hea, 10.0);
    assert!(!revived.dead && revived.dying);
    assert_eq!(revived.voice_quiet_until, 564.0);
    assert_eq!(
        events.0.first(),
        Some(&Event::SayAlways(
            1.0,
            VoiceList::Dying,
            2.0,
            (0.0, 0.0),
            500.0
        ))
    );
}

/// An enemy loses 30 per power, is hurt, starts dying below 200 health
/// and records the shot.
#[test]
fn an_enemy_is_shocked() {
    let patient = character(8.0, 1.0);
    let mut world = world(patient);
    world.mens[0].idd = 0.0;
    let mut state = state();
    let mut events = Events::default();
    assert_eq!(
        heal_gun_applied(
            &mut state,
            &mut world,
            &mut events,
            1.0,
            0,
            (1.0, false, 6.0),
            &|| 500.0
        ),
        Some(())
    );
    let shocked = &world.mens[1];
    assert_eq!(shocked.hea, 70.0);
    assert!(shocked.dying);
    assert_eq!(shocked.regentim, 0.0, "hurt");
    assert_eq!(shocked.lastshotbygun, LastShotByGun::Number(6.0));
    assert_eq!(shocked.whenlastshot, 500.0);
}

/// Favor the shooter: health is kept at 10 at least and its floor and
/// ceiling recorded; a second call lowers the ceiling and keeps the floor.
#[test]
fn favor_the_shooter_keeps_the_health_for_the_server() {
    let patient = character(8.0, 1.0);
    let mut world = world(patient);
    let mut state = state();
    state.mp_favor_the_shooter = true;
    let mut events = Events::default();
    world.mens[1].hea = 5.0;
    world.mens[1].dead = true;
    assert_eq!(
        heal_gun_applied(
            &mut state,
            &mut world,
            &mut events,
            1.0,
            0,
            (1.0, false, 6.0),
            &|| 500.0
        ),
        Some(())
    );
    assert_eq!(world.mens[1].hea, 5.0, "a dead character is not raised");
    assert_eq!(
        state.temp_keep_dmg_belows,
        vec![KeptHealth {
            character: 1.0,
            timer: 500.0,
            hea: 5.0,
            min_hp: 5.0,
            dying: false
        }]
    );
    apply_lowered_hp(&mut state, 1.0, (3.0, true, 4.0), &|| 600.0);
    assert_eq!(
        state.temp_keep_dmg_belows,
        vec![KeptHealth {
            character: 1.0,
            timer: 600.0,
            hea: 3.0,
            min_hp: 3.0,
            dying: true
        }]
    );
}

/// `make_dying` without a dying line only sets the flag; a dying or dead
/// character is left alone.
#[test]
fn make_dying_sets_the_flag_once() {
    let mut world = world(character(8.0, 0.0));
    let mut state = state();
    let mut events = Events::default();
    assert_eq!(
        make_dying(&mut state, &mut world, &mut events, 1.0, &|| 10.0),
        Some(())
    );
    assert!(world.mens[1].dying);
    assert!(events.0.is_empty());
    world.mens[1].hea = 0.0;
    world.mens[1].dying = false;
    assert_eq!(
        make_dying(&mut state, &mut world, &mut events, 1.0, &|| 10.0),
        Some(())
    );
    assert!(!world.mens[1].dying);
}

/// The four `CanShoot` scripts read the gun's shots left.
#[test]
fn can_shoot_needs_shots_left() {
    let mut gun = Gun {
        shots_left: 1.0,
        ..Gun::default()
    };
    for script in [
        CanShootScript::LazyrainAlienLaserRifle,
        CanShootScript::LazyrainAlienLaserRifle2,
        CanShootScript::Darkstar1OwoRl,
        CanShootScript::DitzyFocusBeam,
    ] {
        gun.shots_left = 1.0;
        assert!(can_shoot(script, &gun));
        gun.shots_left = 0.0;
        assert!(!can_shoot(script, &gun));
    }
}

/// A beam gun counts one frame per bullet; others their reload less two.
#[test]
fn fast_firing_counts_reload_frames_per_bullet() {
    let mut state = state();
    let mut gun = Gun {
        total_frames: 12.0,
        speed_multiplier: 2.0,
        stat_count: 1.0,
        model: "gun_pistol".into(),
        ..Gun::default()
    };
    assert!(!is_fast_firing(&state, &gun), "10 / 2 is not below 5");
    gun.stat_count = 2.0;
    assert!(is_fast_firing(&state, &gun));
    gun.stat_count = 1.0;
    gun.total_frames = 100.0;
    gun.model = "ditzy_focus_beam".into();
    assert!(is_fast_firing(&state, &gun));
    state.connection_flag = Some(true);
    assert!(!is_fast_firing(&state, &gun));
}

/// A remote player's fresh shot correction with both health values above
/// zero reads `let angle` before its declaration: the original throws.
#[test]
fn a_remote_shot_with_a_fresh_correction_throws() {
    let mut world = world(character(8.0, 1.0));
    world.mens[0].isplayer = true;
    world.mens[0].idd = 0.0;
    world.mens[0].curwea = 0.0;
    world.mens[0].act_fire = true;
    world.mens[0].real_hea = 100.0;
    world.mens[0].mp_shot_correct = Some(ShotCorrection {
        time: 1000.0,
        ..ShotCorrection::default()
    });
    world.guns = vec![Gun {
        ready: true,
        stat_count: 1.0,
        picken_by: 0.0,
        b_p2: Some(4.0),
        model: "gun_pistol".into(),
        ..Gun::default()
    }];
    let mut state = state();
    state.mp_mode = true;
    state.mp_myid = 1.0;
    state.mp_favor_the_shooter = true;
    state.mc = ClipRef::Character(0);
    state.draws = [0.5].into();
    let mut events = Events::default();
    assert_eq!(
        pb2_game::fire::update_fire(
            &mut state,
            &mut world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut events,
            &|| 1500.0,
            0.0
        ),
        None
    );
}
