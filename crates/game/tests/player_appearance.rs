//! The end of the visible branch of `PlayerLogic` and the redraw it
//! calls, on worlds built by hand, for what no finished scene capture
//! reaches or records: the redraw's `xx`, a split body's redraw, a ghost,
//! model 5, the antigravity field with the kinetic sparks' `ok2` and
//! draws, and a dead bot's corpse.
#![cfg(feature = "physics")]
#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    clippy::unwrap_used,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::antigravity::Separation;
use pb2_game::appearance::update_appearance;
use pb2_game::atom::{Atoms, Projectile, World};
use pb2_game::contact::{Event, Events, Player, State};
use pb2_game::map_load::level::ClipRef;
use pb2_game::physics::dist2_d;
use pb2_game::script_value::ScriptValue;
use pb2_js_number::js_atan2;
use std::collections::VecDeque;
use std::f64::consts::PI;

/// The `Date.now()` of the tick, `PlayerLogic`'s argument.
const TICK_TIME: f64 = 7.0;

/// Character `index` at (`horizontal`, 0), alive, visible, on foot, of
/// team `index`, with atoms `8*index` to `8*index+7` (body, toe, legs,
/// arms, head); its split atoms are its body and toe.
fn character(index: u8, horizontal: f64) -> Player {
    let first = f64::from(index) * 8.0;
    Player {
        io: true,
        visible: true,
        isplayer: index == 0,
        idd: f64::from(index),
        team: f64::from(index),
        hea: 100.0,
        real_hea: 100.0,
        hmax: 100.0,
        alpha: 1.0,
        scale: pb2_game::level_variables::VariableValue::Number(0.0),
        incar: -1.0,
        antigravity_radius: 200.0,
        position_horizontal: horizontal,
        b_body: Some(first),
        b_toe: Some(first + 1.0),
        b_leg1: Some(first + 2.0),
        b_leg2: Some(first + 3.0),
        b_arm1: Some(first + 4.0),
        b_arm2: Some(first + 5.0),
        b_head_start: Some(first + 6.0),
        b_head_end: Some(first + 7.0),
        b_brk1: Some(first),
        b_brk2: Some(first + 1.0),
        ..Player::default()
    }
}

/// The characters' atoms: the body 30 above the position, the toe 3 to
/// the right on the ground, the rest around them; all awake.
fn world(mens: Vec<Player>) -> World {
    let mut atoms = Atoms::default();
    for player in &mens {
        for (horizontal, vertical) in [
            (0.0, -30.0),
            (3.0, 0.0),
            (-2.0, -15.0),
            (2.0, -15.0),
            (-6.0, -32.0),
            (6.0, -32.0),
            (0.0, -45.0),
            (0.0, -50.0),
        ] {
            atoms.ax.push(player.position_horizontal + horizontal);
            atoms.ay.push(vertical);
            atoms.atox.push(0.0);
            atoms.atoy.push(0.0);
            atoms.aof.push(player.idd);
            atoms.aio.push(ScriptValue::Boolean(true));
            atoms.atim.push(ScriptValue::Number(5.0));
        }
    }
    atoms.aactive = vec![ScriptValue::Boolean(true); mens.len()];
    World {
        atoms,
        mens,
        ..World::default()
    }
}

fn state(players: f64, draws: &[f64]) -> State {
    State {
        mc: ClipRef::Character(0),
        mp_myid: 0.0,
        playerstotal: players,
        pulsmax: -1.0,
        thispulspeed: 1.0,
        gspeed: 1.0,
        game_scale: 1.0,
        screen_x: 800.0,
        screen_y: 400.0,
        hq: true,
        draws: VecDeque::from(draws.to_vec()),
        ..State::default()
    }
}

fn run(state: &mut State, world: &mut World, player_index: f64) -> (Option<()>, Events) {
    let mut events = Events::default();
    let mut separation = Separation::default();
    state.mc = pb2_game::atom::slot(player_index).map_or(ClipRef::Undefined, ClipRef::Character);
    let result = update_appearance(
        state,
        world,
        &mut events,
        player_index,
        TICK_TIME,
        &mut separation,
    );
    (result, events)
}

/// A character the view test hid wakes its toe and body, is redrawn at
/// the tick's time with `xx` the angle from body to toe, shows its health
/// bar and skin, and is made visible; its limbs are bent first.
#[test]
fn a_hidden_character_wakes_and_is_redrawn() {
    let mut player = character(0, 0.0);
    player.notseen = true;
    player.visible = false;
    let mut world = world(vec![player]);
    world.atoms.aio = vec![ScriptValue::Boolean(false); 8];
    let mut state = state(1.0, &[]);
    let (result, events) = run(&mut state, &mut world, 0.0);
    assert_eq!(result, Some(()));
    let mover = &world.mens[0];
    assert!(!mover.notseen && mover.visible);
    assert_eq!(world.atoms.aio[0], ScriptValue::Boolean(true));
    assert_eq!(world.atoms.aio[1], ScriptValue::Boolean(true));
    assert_eq!(
        (world.atoms.atim[0], world.atoms.atim[1]),
        (ScriptValue::Number(0.0), ScriptValue::Number(0.0))
    );
    assert_eq!(world.atoms.atim[2], ScriptValue::Number(5.0));
    assert_eq!(state.xx, js_atan2(3.0, 30.0));
    assert!(matches!(events.0.first(), Some(Event::LimbBones(0.0, _))));
    assert_eq!(state.minus_trans.map(|minus| 1.0 - minus), state.trans);
    let body_parts = match events.0.get(1) {
        Some(Event::RedrawCharacter(0.0, TICK_TIME, parts)) => parts.body_parts,
        _ => None,
    };
    assert!(body_parts.is_some(), "{:?}", events.0.get(1));
    let body_parts = body_parts.unwrap_or_default();
    assert_eq!(body_parts.body.rotation, -state.xx / PI * 180.0);
    assert_eq!(body_parts.leg2.horizontal, body_parts.leg1.horizontal + 2.0);
    assert_eq!(body_parts.arm2.vertical, body_parts.arm1.vertical);
    assert_eq!(
        events.0[2..],
        vec![
            Event::UpdateHealthBar(0.0, 100.0, 100.0, 100.0, 1.0),
            Event::AnimateSkin(0.0, 33.333_333_3),
        ]
    );
}

/// The redraw of a split body measures `xx` to its upper split atom while
/// blood is shown, and to the toe without it; asleep, it keeps `xx`.
#[test]
fn a_split_body_is_redrawn_along_its_upper_part_with_blood() {
    let mut player = character(0, 0.0);
    player.brk_body = true;
    player.b_brk1 = Some(6.0);
    let mut world = world(vec![player]);
    let mut state = state(1.0, &[]);
    state.violence = true;
    assert_eq!(run(&mut state, &mut world, 0.0).0, Some(()));
    assert_eq!(state.xx, js_atan2(0.0, -15.0));
    state.violence = false;
    assert_eq!(run(&mut state, &mut world, 0.0).0, Some(()));
    assert_eq!(state.xx, js_atan2(3.0, 30.0));
    world.atoms.aio = vec![ScriptValue::Boolean(false); 8];
    state.xx = 9.0;
    assert_eq!(run(&mut state, &mut world, 0.0).0, Some(()));
    assert_eq!(state.xx, 9.0);
}

/// A living ghost fades by 0.02 per tick; a dying one flickers at 0.05
/// plus a tenth of a draw; in the multiplayer app neither.
#[test]
fn a_ghost_fades_and_flickers_while_dying() {
    let mut player = character(0, 0.0);
    player.is_ghost = true;
    let mut world = world(vec![player]);
    let mut state = state(1.0, &[0.5]);
    assert_eq!(run(&mut state, &mut world, 0.0).0, Some(()));
    assert_eq!(world.mens[0].alpha, 1.0 - 0.02);
    world.mens[0].dying = true;
    assert_eq!(run(&mut state, &mut world, 0.0).0, Some(()));
    assert_eq!(world.mens[0].alpha, 0.05 + 0.5 * 0.1);
    assert!(state.draws.is_empty());
    state.mp_mode = true;
    state.mp_app = true;
    assert_eq!(run(&mut state, &mut world, 0.0).0, Some(()));
    assert_eq!(world.mens[0].alpha, 0.05 + 0.5 * 0.1);
}

/// Model 5 is hidden after being made visible, except in the
/// multiplayer app.
#[test]
fn model_five_is_hidden() {
    let mut player = character(0, 0.0);
    player.char = 5.0;
    let mut world = world(vec![player]);
    let mut state = state(1.0, &[]);
    assert_eq!(run(&mut state, &mut world, 0.0).0, Some(()));
    assert!(!world.mens[0].visible);
    state.mp_mode = true;
    state.mp_app = true;
    assert_eq!(run(&mut state, &mut world, 0.0).0, Some(()));
    assert!(world.mens[0].visible);
}

/// The field pushes the bodies of character 0 and of the living
/// character 1 on foot 40 units away apart, and both characters; a draw
/// above 0.7 shows a spark at each body, each on screen so each draws its
/// rotation and sets `ok2`. Character 2, in a vehicle, is left alone.
#[test]
fn the_field_pushes_a_character_apart_with_sparks() {
    let mut player = character(0, 0.0);
    player.antigravity = 1.0;
    let mut driver = character(2, 10.0);
    driver.incar = 0.0;
    let mut world = world(vec![player, character(1, 40.0), driver]);
    let mut state = state(3.0, &[0.8, 0.1, 0.2]);
    let (result, events) = run(&mut state, &mut world, 0.0);
    assert_eq!(result, Some(()));
    let distance = dist2_d(-40.0, 0.0, 0.0, 0.0) * 1.5;
    let push = -40.0 / distance;
    let atoms = &world.atoms;
    assert_eq!(atoms.atox[0], push * 1.0 * 6.0);
    assert_eq!(atoms.atox[8], -(push * 1.0 * 6.0));
    assert_eq!((atoms.atoy[0], atoms.atoy[8]), (0.0, 0.0));
    assert_eq!(atoms.atox[16], 0.0);
    assert_eq!(world.mens[0].tox, push * 1.0);
    assert_eq!(world.mens[1].tox, -(push * 1.0));
    assert_eq!(world.mens[2].tox, 0.0);
    assert!(state.ok2);
    assert!(state.draws.is_empty());
    assert_eq!(state.i2, 0.0, "the projectile loop runs no pass");
    let sparks: Vec<(f64, f64, f64, f64)> = events
        .0
        .iter()
        .filter_map(|event| match event {
            Event::Effect(slot, spark) => Some((
                *slot,
                spark.position_horizontal,
                spark.position_vertical,
                spark.kind?,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        sparks,
        vec![(0.0, 0.0, -30.0, 13.0), (0.0, 40.0, -30.0, 13.0)],
        "with no slots (maxef 0) each spark takes slot 0 and releases the last"
    );
    assert!(events.0.contains(&Event::RemoveEffect(0.0)));
}

/// A spark off the screen draws nothing and clears `ok2`.
#[test]
fn a_spark_off_the_screen_draws_nothing() {
    let mut player = character(0, 0.0);
    player.antigravity = 1.0;
    let mut world = world(vec![player, character(1, 40.0)]);
    let mut state = state(2.0, &[0.8]);
    state.ok2 = true;
    state.game_horizontal = 5000.0;
    assert_eq!(run(&mut state, &mut world, 0.0).0, Some(()));
    assert!(!state.ok2);
    assert!(state.draws.is_empty());
}

fn projectile(cclass: f64, master: f64, attached: f64, horizontal: f64) -> Projectile {
    Projectile {
        visible: true,
        cclass,
        master,
        attached,
        position_horizontal: horizontal,
        position_vertical: -30.0,
        spx: 1.0,
        ..Projectile::default()
    }
}

/// In the field, a grenade's atom is pushed off and woken and the
/// character takes a fifth of the push; another projectile is turned away
/// and the character takes a tenth; each of the other team becomes the
/// character's. A hidden projectile and an empty slot are skipped.
#[test]
fn the_field_throws_grenades_and_turns_projectiles() {
    let mut player = character(0, 0.0);
    player.antigravity = 1.0;
    let mut world = world(vec![player, character(1, 1000.0)]);
    world.atoms.aio[9] = ScriptValue::Boolean(false);
    let mut hidden = projectile(1.0, 1.0, -1.0, 10.0);
    hidden.visible = false;
    world.puls = vec![
        Some(projectile(6.0, 1.0, 9.0, 20.0)),
        None,
        Some(projectile(1.0, 1.0, -1.0, -30.0)),
        Some(hidden),
    ];
    let mut state = state(2.0, &[0.1, 0.1]);
    state.pulsmax = 3.0;
    assert_eq!(run(&mut state, &mut world, 0.0).0, Some(()));
    let grenade_distance = dist2_d(-20.0, 0.0, 0.0, 0.0) * 1.5 / 7.5;
    assert_eq!(world.atoms.atox[9], 20.0 / grenade_distance);
    assert_eq!(world.atoms.aio[9], ScriptValue::Boolean(true));
    assert_eq!(world.atoms.atim[9], ScriptValue::Number(0.0));
    assert_eq!(state.i3, 9.0);
    let bullet_distance = dist2_d(30.0, 0.0, 0.0, 0.0) * 1.5 / 7.5;
    let bullet = world.puls[2].as_ref().unwrap();
    let speed = 1.0 - 30.0 / bullet_distance;
    assert_eq!(bullet.spx, speed);
    assert_eq!(bullet.rotation, 270.0 - js_atan2(speed, 0.0) / PI * 180.0);
    assert_eq!(
        world.mens[0].tox,
        -20.0 / grenade_distance * 0.2 + 30.0 / bullet_distance * 0.1
    );
    assert_eq!(world.puls[0].as_ref().unwrap().master, 0.0);
    assert_eq!(world.puls[2].as_ref().unwrap().master, 0.0);
    assert_eq!(world.puls[3].as_ref().unwrap().master, 1.0);
    assert_eq!(state.i2, 4.0);
    assert!(state.draws.is_empty());
}

/// An enemy bot's corpse counts `deadtim` only on the plain settings,
/// fades by 0.1 after 200 ticks, and once transparent leaves the game:
/// its atoms are disposed of, their indices become NaN and its clip is
/// removed.
#[test]
fn an_enemy_corpse_fades_and_leaves() {
    let mut bot = character(1, 40.0);
    bot.dead = true;
    bot.hea = -10.0;
    bot.deadtim = 200.0;
    bot.alpha = 0.05;
    let mut world = world(vec![character(0, 0.0), bot]);
    let mut state = state(2.0, &[]);
    assert_eq!(run(&mut state, &mut world, 1.0).0, Some(()));
    assert_eq!(world.mens[1].deadtim, 200.0, "high quality keeps the count");
    assert!(world.mens[1].io);
    state.hq = false;
    let (result, events) = run(&mut state, &mut world, 1.0);
    assert_eq!(result, Some(()));
    let corpse = &world.mens[1];
    assert_eq!(corpse.deadtim, 201.0);
    assert!(corpse.alpha < 0.0);
    assert!(!corpse.io && !corpse.visible);
    assert_eq!((corpse.b_toe, corpse.b_brk2), (None, None));
    assert_eq!(world.atoms.aactive[1], ScriptValue::Boolean(false));
    assert_eq!(world.atoms.aio[8], ScriptValue::Number(-1.0));
    assert_eq!(world.atoms.aof[15], f64::INFINITY);
    assert_eq!(events.0.last(), Some(&Event::RemoveCharacterClip(1.0)));
}

/// While the simulation is behind, a corpse past 100 ticks loses 0.4; in
/// multiplayer a transparent corpse leaves the game but keeps its atoms.
#[test]
fn a_corpse_in_multiplayer_keeps_its_atoms() {
    let mut bot = character(1, 40.0);
    bot.dead = true;
    bot.deadtim = 150.0;
    bot.alpha = 0.5;
    let mut world = world(vec![character(0, 0.0), bot]);
    let mut state = state(2.0, &[]);
    state.c_sim_stress = true;
    assert_eq!(run(&mut state, &mut world, 1.0).0, Some(()));
    assert_eq!(world.mens[1].alpha, 0.5 - 0.4);
    assert!(world.mens[1].io);
    world.mens[1].alpha = 0.05;
    world.mens[1].deadtim = 250.0;
    state.c_sim_stress = false;
    state.mp_mode = true;
    let (result, events) = run(&mut state, &mut world, 1.0);
    assert_eq!(result, Some(()));
    assert_eq!(world.mens[1].deadtim, 251.0, "multiplayer counts");
    assert!(!world.mens[1].io);
    assert_eq!(world.mens[1].b_toe, Some(9.0));
    assert!(!events.0.contains(&Event::RemoveCharacterClip(1.0)));
}
