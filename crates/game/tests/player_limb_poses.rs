//! Limb poses of `PlayerLogic` (frame2.js:37071–37373) on worlds built by
//! hand, for the branches no finished scene capture reaches: no capture
//! pulls with the kinetic key (37088–37237), holds a gun while firing or
//! pulling (37241–37254), swings without the psi blade (37263–37268), is
//! dying (37078–37086), swims (37308–37370) or has fallen flat (37071).
//! The arms' targets go through the translated `turn_bone` on a copy of
//! the world; the rest is worked out from the original's statements.
#![cfg(feature = "physics")]
#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::atom::{Atoms, World};
use pb2_game::bone::turn_bone;
use pb2_game::contact::{Event, Events, Player, State};
use pb2_game::integration::Gun;
use pb2_game::limb_pose::update_limb_poses;
use pb2_game::map_load::level::ClipRef;
use pb2_game::physics::dist2_d;
use pb2_game::player_logic::Center;
use pb2_game::script_value::ScriptValue;
use pb2_js_number::{js_cos, js_sin};
use std::collections::VecDeque;

/// Index of the first atom after the characters' atoms in a world of two
/// characters: the gun's atom.
const GUN_ATOM: usize = 16;

/// The original's diagonal share of the stroke (frame2.js:37327).
#[expect(clippy::approx_constant, reason = "The original writes 0.7071")]
const DIAGONAL_SHARE: f64 = 0.7071;

/// `owner_base_guns` of the hand-built worlds.
const GUN_OWNERS: f64 = 1000.0;

/// Character `index` at (`horizontal`, `vertical`), stable, alive, on
/// foot and empty-handed, of team `index`, with atoms `8*index` to
/// `8*index+7` (body, toe, legs, arms, head).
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
        side: 1.0,
        stand: true,
        incar: -1.0,
        curwea: -1.0,
        hunt: -1.0,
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

/// The characters' atoms around their positions, owned by them, and one
/// more atom at (`300`, `50`) owned by gun 0.
fn world(mens: Vec<Player>) -> World {
    let mut atoms = Atoms::default();
    let mut push = |horizontal: f64, vertical: f64, owner: f64| {
        atoms.ax.push(horizontal);
        atoms.ay.push(vertical);
        atoms.atox.push(0.0);
        atoms.atoy.push(0.0);
        atoms.aof.push(owner);
        atoms.aio.push(ScriptValue::Boolean(false));
        atoms.aactive.push(ScriptValue::Undefined);
        atoms.atim.push(ScriptValue::Number(5.0));
    };
    for player in &mens {
        for offset in [-30.0, -34.0, -3.0, -3.0, -40.0, -40.0, -55.0, -60.0] {
            push(
                player.position_horizontal,
                player.position_vertical + offset,
                player.idd,
            );
        }
    }
    push(300.0, 50.0, GUN_OWNERS);
    World {
        atoms,
        mens,
        guns: vec![Gun {
            picken_by: -1.0,
            xpos1: 1.0,
            xpos2: 0.5,
            ..Gun::default()
        }],
        ..World::default()
    }
}

fn state(draws: &[f64]) -> State {
    State {
        mc: ClipRef::Character(0),
        mp_myid: 0.0,
        playerstotal: 2.0,
        thispulspeed: 1.0,
        gspeed: 1.0,
        gspeed2: 1.0,
        kinetic_range: 750.0,
        cinetic_target: -1.0,
        owner_base_guns: GUN_OWNERS,
        owner_range: 1000.0,
        draws: VecDeque::from(draws.to_vec()),
        ..State::default()
    }
}

fn run(state: &mut State, world: &mut World, water_friction: ScriptValue) -> Events {
    run_with_center(state, world, water_friction).0
}

/// Run the block; returns its events and `PlayerLogic`'s `cx` and `cy`
/// after it.
fn run_with_center(
    state: &mut State,
    world: &mut World,
    water_friction: ScriptValue,
) -> (Events, Center) {
    let mut events = Events::default();
    let mut center = Center::default();
    let index = state.mc.character().map_or(f64::NAN, |slot| {
        f64::from(u32::try_from(slot).unwrap_or(u32::MAX))
    });
    assert_eq!(
        update_limb_poses(
            state,
            world,
            &mut events,
            index,
            water_friction,
            &mut center,
            &|| 0.0
        ),
        Some(())
    );
    assert!(state.draws.is_empty(), "draws left: {:?}", state.draws);
    (events, center)
}

/// `turn_bone` of `atom` of `mc` toward `target` on `world`.
fn turn(state: &State, world: &mut World, atom: u32, target: (f64, f64), power: f64) {
    let owner = state.mc.character().unwrap_or_default();
    assert!(turn_bone(state, world, f64::from(atom), target, owner, power).is_some());
}

/// The local player reaches with its back arm, turned 0.2 toward its
/// side, and pulls an enemy's body toward the aim at the arm's distance:
/// the pull of `cx`, `cy` moves the body, a quarter of it pushes the
/// player back, the enemy flies, loses stability in the air, is alerted
/// and hunts the player; a draw below 0.3 shows both effects, and the
/// atom wakes (37088–37205). The back arm then stays as the pull left it
/// (37286).
#[test]
fn the_kinetic_pull_moves_an_enemy_and_alerts_it() {
    let mut mover = character(0, 0.0, 100.0);
    mover.tary = 400.0;
    let mut enemy = character(1, 300.0, 100.0);
    enemy.stand = false;
    enemy.isplayer = false;
    let mut world = world(vec![mover, enemy]);
    let mut state = state(&[0.1, 0.5]);
    state.key_kinetic = true;
    state.kinetic_through_walls = true;
    state.cinetic_target = 8.0;
    state.game_scale = 1.0;
    state.screen_x = 800.0;
    state.screen_y = 400.0;
    state.game_horizontal = -400.0;
    let mut expected = world.clone();
    turn(
        &state,
        &mut expected,
        5,
        (js_sin(0.2) * 30.0, 70.0 + js_cos(0.2) * 30.0),
        1.0,
    );
    let (events, center) = run_with_center(&mut state, &mut world, ScriptValue::Boolean(true));
    let (arm_horizontal, arm_vertical) = (expected.atoms.ax[5], expected.atoms.ay[5]);
    let reach = dist2_d(arm_horizontal, arm_vertical, 0.0, 400.0);
    let pull_horizontal = (arm_horizontal + js_sin(0.0) * reach - 300.0) / reach * 4.0;
    let pull_vertical = (arm_vertical + js_cos(0.0) * reach - 70.0) / reach * 4.0;
    let strength = dist2_d(pull_horizontal, pull_vertical, 0.0, 0.0);
    let strength = if strength < 50.0 {
        50.0
    } else {
        strength
    };
    let full = (strength / 30.0).min(1.0);
    let pull_horizontal = pull_horizontal / strength * 100.0 * full;
    let pull_vertical = pull_vertical / strength * 100.0 * full;
    assert_eq!(state.horizontal_contact, strength);
    assert_eq!(
        center.horizontal,
        ScriptValue::Number(pull_horizontal * 0.25)
    );
    assert_eq!(center.vertical, ScriptValue::Number(pull_vertical * 0.25));
    assert_eq!(world.atoms.ax[5], arm_horizontal);
    assert_eq!(world.atoms.atox[8], pull_horizontal);
    assert_eq!(world.atoms.atoy[8], pull_vertical);
    assert_eq!(world.atoms.atox[0], -(pull_horizontal * 0.25));
    assert_eq!(world.mens[0].tox, -(pull_horizontal * 0.25 / 6.0));
    assert_eq!(world.mens[0].wep_pause, 1.0);
    assert_eq!(world.mens[1].tox, pull_horizontal * 0.25 / 6.0);
    assert_eq!(world.mens[1].hunt, 0.0);
    assert!(world.mens[1].stability < 1.0);
    assert_eq!(world.atoms.aio[8], ScriptValue::Boolean(true));
    assert_eq!(world.atoms.atim[8], ScriptValue::Number(0.0));
    assert_eq!(state.cinetic_target, 8.0);
    assert!(
        !state.ok2,
        "the arm's spark is off the screen, the atom's drew 0.5"
    );
    let sparks: Vec<(f64, f64, f64, f64, f64, f64)> = events
        .0
        .iter()
        .filter_map(|event| match event {
            Event::Effect(slot, spark) => Some((
                *slot,
                spark.kind?,
                spark.position_horizontal,
                spark.position_vertical,
                spark.rotation,
                spark.blending,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        events.0.len(),
        2,
        "only the atom's spark is shown: added, then set up"
    );
    assert_eq!(sparks, vec![(0.0, 13.0, 300.0, 70.0, 180.0, 2.0)]);
}

/// A pulled gun held by a teammate who may drop guns leaves its hands
/// (`curwea` and `picken_by` -1, `ok` false) and stays held; held by an
/// enemy it is let go (`cinetic_target` -1); an atom whose `aactive` is
/// 1000 neither pushes back nor frees its gun (37159, 37209–37231).
#[test]
fn the_kinetic_pull_takes_a_gun_from_a_teammate_only() {
    for (team, active, taken) in [
        (0.0, ScriptValue::Undefined, true),
        (1.0, ScriptValue::Undefined, false),
        (0.0, ScriptValue::Number(1000.0), false),
    ] {
        let mut holder = character(1, 300.0, 100.0);
        holder.team = team;
        holder.can_drop_guns = true;
        holder.curwea = 0.0;
        let mut world = world(vec![character(0, 0.0, 100.0), holder]);
        world.guns[0].picken_by = 1.0;
        world.atoms.aactive[GUN_ATOM] = active;
        let mut state = state(&[0.9]);
        state.key_kinetic = true;
        state.kinetic_through_walls = true;
        state.cinetic_target = 16.0;
        run(&mut state, &mut world, ScriptValue::Boolean(true));
        let pushed_back = active == ScriptValue::Undefined;
        assert_eq!(world.atoms.atox[0] != 0.0, pushed_back);
        if taken {
            assert_eq!(world.mens[1].curwea, -1.0);
            assert_eq!(world.guns[0].picken_by, -1.0);
            assert!(!state.ok);
            assert_eq!(state.cinetic_target, 16.0);
        } else {
            assert_eq!(world.mens[1].curwea, 0.0);
            assert_eq!(world.guns[0].picken_by, 1.0);
            let expected_target = if pushed_back {
                -1.0
            } else {
                16.0
            };
            assert_eq!(state.cinetic_target, expected_target);
        }
    }
}

/// A bot firing a gun holds it with both hands at the gun's reaches, at
/// 0.7 of the strength times 1.5 (37241–37248).
#[test]
fn a_firing_bot_holds_its_gun_with_both_hands() {
    let mut bot = character(1, 300.0, 100.0);
    bot.isplayer = false;
    bot.curwea = 0.0;
    bot.act_fire = true;
    bot.ang = 1.0;
    let mut world = world(vec![character(0, 0.0, 100.0), bot]);
    let mut state = state(&[]);
    state.mc = ClipRef::Character(1);
    let mut expected = world.clone();
    let power = 1.0 * 0.7 * 1.5;
    turn(
        &state,
        &mut expected,
        12,
        (300.0 + js_sin(1.0) * 30.0, 70.0 + js_cos(1.0) * 30.0),
        power,
    );
    turn(
        &state,
        &mut expected,
        13,
        (
            300.0 + js_sin(1.0) * 30.0 * 0.5,
            70.0 + js_cos(1.0) * 30.0 * 0.5,
        ),
        power,
    );
    run(&mut state, &mut world, ScriptValue::Boolean(true));
    assert_eq!(state.xx, 0.7);
    assert_eq!(world.atoms, expected.atoms);
}

/// The local player pulling with the kinetic key and holding a gun
/// without firing holds it with the front hand only, half as far and 15
/// lower, after the pull's back arm (37090, 37251–37254).
#[test]
fn a_pulling_player_holds_its_gun_with_the_front_hand() {
    let mut mover = character(0, 0.0, 100.0);
    mover.curwea = 0.0;
    let mut world = world(vec![mover, character(1, 300.0, 100.0)]);
    let mut state = state(&[]);
    state.key_kinetic = true;
    let mut expected = world.clone();
    turn(
        &state,
        &mut expected,
        5,
        (js_sin(0.2) * 30.0, 70.0 + js_cos(0.2) * 30.0),
        1.0,
    );
    turn(
        &state,
        &mut expected,
        4,
        (js_sin(0.0) * 15.0, 70.0 + js_cos(0.0) * 15.0 + 15.0),
        1.5,
    );
    let mut expected_mover = expected.mens[0].clone();
    expected_mover.wep_pause = 1.0;
    run(&mut state, &mut world, ScriptValue::Boolean(true));
    assert_eq!(world.atoms, expected.atoms);
    assert_eq!(world.mens[0], expected_mover);
}

/// Without the psi blade the swing is 0.9 as strong and reaches
/// `30±sin(melee_ani)*15`, the longer arm held to 30 (37263–37280).
#[test]
fn a_swing_without_the_psi_blade_is_shorter() {
    let mut mover = character(0, 0.0, 100.0);
    mover.act_fire = true;
    mover.melee_ani = 1.0;
    let mut world = world(vec![mover, character(1, 300.0, 100.0)]);
    let mut state = state(&[]);
    state.no_psi = true;
    let mut expected = world.clone();
    let power = 0.6 * 0.9;
    let back_reach = 30.0 - js_sin(1.0) * 15.0;
    turn(
        &state,
        &mut expected,
        4,
        (
            js_sin(0.0 - 0.1 + js_sin(1.0) * 0.3) * 30.0,
            70.0 + js_cos(0.0 - 0.1 + js_sin(1.0) * 0.3) * 30.0,
        ),
        power,
    );
    turn(
        &state,
        &mut expected,
        5,
        (
            js_sin(0.0 + 0.1 + js_cos(1.0) * 0.3) * back_reach,
            70.0 + js_cos(0.0 + 0.1 + js_sin(1.0) * 0.3) * back_reach,
        ),
        power,
    );
    run(&mut state, &mut world, ScriptValue::Boolean(true));
    assert_eq!(state.xx, power);
    assert_eq!(state.horizontal_contact, 30.0);
    assert_eq!(state.vertical_contact, back_reach);
    assert_eq!(world.atoms, expected.atoms);
}

/// A dying player turns its arms at 0.9 of the strength, a dying bot at
/// 0.7 of a fallen character's 0.8 (37074–37086); below stability -1 no
/// limb moves (37071).
#[test]
fn dying_and_fallen_characters_turn_weaker_or_not_at_all() {
    for (isplayer, stability, strength) in [
        (true, 1.0, 1.0 * 0.9),
        (false, -0.5, 0.8 * 0.7),
        (true, -1.0, 42.0),
    ] {
        let mut mover = character(0, 0.0, 100.0);
        mover.dying = true;
        mover.isplayer = isplayer;
        mover.stability = stability;
        let mut world = world(vec![mover, character(1, 300.0, 100.0)]);
        let mut state = state(&[]);
        state.xx = 42.0;
        let before = world.atoms.clone();
        run(&mut state, &mut world, ScriptValue::Boolean(true));
        assert_eq!(state.xx, strength);
        assert_eq!(world.atoms == before, stability <= -1.0);
    }
}

/// In water without friction the stroke is 0.36, times 0.7071 on a
/// diagonal; right and up push the body, toe and head, the idle phase
/// gains 0.1, the legs kick, and standing on the bottom with up held
/// leaps at -8 with stability 0.7 (37308–37369).
#[test]
fn swimming_without_friction_leaps_from_the_bottom() {
    let mut mover = character(0, 0.0, 100.0);
    mover.inwater = true;
    mover.act_movex = 1.0;
    mover.act_movey = -1.0;
    let mut world = world(vec![mover, character(1, 300.0, 100.0)]);
    let mut state = state(&[]);
    let mut expected = world.clone();
    turn(&state, &mut expected, 4, (5.0, 95.0), 0.3);
    let stroke = 0.36 * 1.0 * DIAGONAL_SHARE;
    run(&mut state, &mut world, ScriptValue::Number(0.0));
    let kick = js_sin(0.1 * 2.0) * 0.3 * 1.0;
    assert_eq!(state.horizontal_contact, stroke);
    let atoms = &world.atoms;
    assert_eq!(atoms.atox[0], 3.0 * stroke);
    assert_eq!(atoms.atox[1], 1.0 * stroke);
    assert_eq!(atoms.atox[6], 1.0 * stroke);
    assert_eq!(atoms.atox[7], 1.0 * stroke);
    assert_eq!(atoms.atoy[0], -8.0);
    assert_eq!(atoms.atoy[1], -(2.0 * stroke));
    assert_eq!(atoms.atoy[6], -(1.0 * stroke));
    assert_eq!(atoms.atoy[2], kick);
    assert_eq!(atoms.atoy[3], -kick);
    assert_eq!(atoms.ax[4], expected.atoms.ax[4]);
    let mover = &world.mens[0];
    assert_eq!(mover.idle_phase, 0.1);
    assert_eq!(mover.toy, -8.0);
    assert_eq!(mover.stability, 0.7);
}

/// In a multiplayer game not of the team mode the stroke in water with
/// friction is 1; left and down push the other way, and in the air there
/// is no leap (37318–37320, 37338–37359).
#[test]
fn swimming_in_multiplayer_strokes_at_one() {
    let mut mover = character(0, 0.0, 100.0);
    mover.inwater = true;
    mover.stand = false;
    mover.act_movex = -1.0;
    mover.act_movey = 1.0;
    let mut world = world(vec![mover, character(1, 300.0, 100.0)]);
    let mut state = state(&[]);
    state.mp_mode = true;
    state.game_mode = 1.0;
    run(&mut state, &mut world, ScriptValue::Number(0.5));
    let stroke = 1.0 * DIAGONAL_SHARE;
    assert_eq!(state.horizontal_contact, stroke);
    let atoms = &world.atoms;
    assert_eq!(atoms.atox[0], -(3.0 * stroke));
    assert_eq!(atoms.atoy[0], 3.0 * stroke);
    assert_eq!(atoms.atoy[1], 2.0 * stroke);
    assert_eq!(world.mens[0].stability, 1.0);
}
