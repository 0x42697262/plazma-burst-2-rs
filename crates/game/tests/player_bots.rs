//! The bot control of `player_logic` and its callees `changed_gun`,
//! `redraw_psi`, `calc_wep_priority`, `check_cross` and `trace_point`,
//! on worlds built by hand. No player snapshot has a bot, so these pin
//! the translated order of draws and writes.
#![cfg(feature = "physics")]

use pb2_game::atom::{Atoms, Projectile, World};
use pb2_game::contact::{Event, Events, Player, State, Subject};
use pb2_game::integration::Gun;
use pb2_game::player_logic::player_logic;
use pb2_game::script_value::ScriptValue;
use pb2_game::trace::{check_cross, trace_point};
use pb2_game::weapon::{calc_wep_priority, changed_gun};

/// Atom slots shared by every character of these worlds.
const ATOMS: usize = 8;

fn character(team: f64, position_horizontal: f64, isplayer: bool) -> Player {
    Player {
        io: true,
        isplayer,
        hea: 100.0,
        hmax: 100.0,
        incar: -1.0,
        hunt: -1.0,
        curwea: -1.0,
        team,
        side: 1.0,
        position_horizontal,
        position_vertical: 0.0,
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
    }
}

fn world(players: Vec<Player>) -> World {
    let zeros = vec![0.0; ATOMS];
    World {
        atoms: Atoms {
            ax: zeros.clone(),
            ay: zeros.clone(),
            atox: zeros.clone(),
            atoy: zeros,
            arad: vec![10.0; ATOMS],
            atim: vec![ScriptValue::Number(0.0); ATOMS],
            ..Atoms::default()
        },
        mens: players,
        ..World::default()
    }
}

fn state(players: f64) -> State {
    State {
        playerstotal: players,
        gspeed: 1.0,
        gspeed2: 1.0,
        thispulspeed: 1.0,
        global_regen_delay: 1.0,
        game_scale: 1.0,
        hscreen_x: 400.0,
        hscreen_y: 200.0,
        screen_x: 800.0,
        screen_y: 400.0,
        hunt_lost: 220.0,
        render_min_x: -1000.0,
        render_max_x: 1000.0,
        render_min_y: -1000.0,
        render_max_y: 1000.0,
        g_minx: -1000.0,
        g_maxx: 1000.0,
        g_miny: -1000.0,
        g_maxy: 1000.0,
        ..State::default()
    }
}

fn second(world: &World) -> Player {
    world.mens.get(1).cloned().unwrap_or_default()
}

/// The local player (slot 0) draws its scan chance first; the bot then
/// draws its weapon roll, the look angle, the body atom and the two head
/// offsets, spots the local player as an enemy and hunts it. With no
/// floor under its toe it jumps.
#[test]
fn a_bot_spots_an_enemy_ahead_and_jumps_a_gap() {
    let mut world = world(vec![
        character(1.0, 100.0, true),
        character(2.0, 0.0, false),
    ]);
    let mut state = state(2.0);
    state.draws = [0.5, 0.0, 0.0, 0.0, 0.5, 0.5].into();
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
    let bot = second(&world);
    assert!(state.draws.is_empty());
    assert_eq!(bot.hunt.to_bits(), 0.0_f64.to_bits());
    assert_eq!(bot.act_movey.to_bits(), (-1.0_f64).to_bits());
    assert_eq!(bot.act_movex.to_bits(), 0.0_f64.to_bits());
    assert_eq!(bot.tarx.to_bits(), (200.0_f64 / 11.0).to_bits());
    assert_eq!(bot.tary.to_bits(), (-41.0_f64 / 11.0).to_bits());
    assert_eq!(state.mc2, Some(Subject::Character(0)));
    assert_eq!(state.i4.to_bits(), (-1.0_f64).to_bits());
    assert!(state.ok);
}

/// A turret (`botaction` 4) is left alone: no draw and no write.
#[test]
fn a_turret_is_not_controlled() {
    let mut turret = character(2.0, 0.0, false);
    turret.botaction = 4.0;
    turret.act_movex = 1.0;
    let mut world = world(vec![character(1.0, 100.0, true), turret]);
    let mut state = state(2.0);
    state.draws = [0.5].into();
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
    assert!(state.draws.is_empty());
    assert_eq!(second(&world).act_movex.to_bits(), 1.0_f64.to_bits());
}

/// A bot without draws left throws where the original calls
/// `Math.random()`: the weapon roll.
#[test]
fn a_missing_draw_stops_the_bot() {
    let mut world = world(vec![
        character(1.0, 100.0, true),
        character(2.0, 0.0, false),
    ]);
    let mut state = state(2.0);
    state.draws = [0.5].into();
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

/// An enemy bullet whose next ten ticks cross the bot's legs makes it
/// jump and hunt the shooter.
#[test]
fn a_bot_jumps_a_bullet_and_hunts_the_shooter() {
    let mut world = world(vec![
        character(1.0, 1000.0, true),
        character(2.0, 0.0, false),
    ]);
    world.puls = vec![Some(Projectile {
        visible: true,
        master: 0.0,
        position_horizontal: 50.0,
        position_vertical: -30.0,
        spx: -10.0,
        ..Projectile::default()
    })];
    world.atoms.ay = vec![-500.0; ATOMS];
    let mut state = state(2.0);
    state.render_max_x = 2000.0;
    state.draws = [0.5, 0.0, 0.0].into();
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
    let bot = second(&world);
    assert!(state.draws.is_empty());
    assert_eq!(bot.hunt.to_bits(), 0.0_f64.to_bits());
    assert!(!state.ok);
    assert_eq!(state.i4.to_bits(), 0.0_f64.to_bits());
    assert_eq!(bot.act_movey.to_bits(), (-1.0_f64).to_bits());
}

/// `changed_gun` pauses a living character, redraws the local player's
/// weapon bar and shows the psi blade of an unarmed one.
#[test]
fn changing_to_no_gun_shows_the_psi_blade() {
    let mut world = world(vec![character(1.0, 0.0, true)]);
    let mut state = state(1.0);
    let mut events = Events::default();
    assert_eq!(
        changed_gun(&mut state, &mut world, &mut events, 0.0),
        Some(())
    );
    let me = world.mens.first().cloned().unwrap_or_default();
    assert_eq!(me.wep_pause.to_bits(), 1.0_f64.to_bits());
    assert!(me.arm1_psi_visible && me.arm2_psi_visible);
    assert_eq!(
        format!("{:?}", events.0),
        format!(
            "{:?}",
            vec![
                Event::UpdateWeps,
                Event::RedrawClipScales(0.0, f64::NAN, f64::NAN)
            ]
        )
    );
}

/// `calc_wep_priority` of a free, ready gun: damage terms halved, less
/// the spread over the shots per frame, times the class weight.
#[test]
fn a_free_gun_ranks_by_damage_and_spread() {
    let mut world = world(Vec::new());
    world.guns = vec![Gun {
        picken_by: -1.0,
        stat_class: 1.0,
        stat_power: 10.0,
        stat_count: 2.0,
        total_frames: 20.0,
        current_frame: 20.0,
        ready: true,
        stat_averange: 1.0,
        av: 1.0,
        ..Gun::default()
    }];
    let mut state = state(0.0);
    let priority = calc_wep_priority(&mut state, &world, 0.0);
    let damage = 10.0_f64 * 2.0 / 20.0 * 100.0 + 10.0 * 2.0 * 6.0;
    let halved = damage / 2.0;
    let expected = (halved - (1.0 + 1.0) * (20.0 / 2.0)) * 1.7;
    assert_eq!(priority.map(f64::to_bits), Some(expected.to_bits()));
}

/// `check_cross` ignores its ninth parameter and leaves the crossing in
/// `retux`, `retuy`.
#[test]
fn check_cross_finds_the_crossing() {
    let mut state = state(0.0);
    assert!(check_cross(
        &mut state, -10.0, 0.0, 10.0, 0.0, 0.0, -10.0, 0.0, 10.0, 99.0
    ));
    assert_eq!(state.retux.to_bits(), 0.0_f64.to_bits());
    assert_eq!(state.retuy.to_bits(), 0.0_f64.to_bits());
}

/// `trace_point` with atom collisions on stops at a large awake atom.
#[test]
fn trace_point_meets_a_large_atom() {
    let mut world = world(Vec::new());
    world.atoms.aio = vec![pb2_game::script_value::ScriptValue::Boolean(true); ATOMS];
    let mut state = state(0.0);
    state.atotal = 1.0;
    state.ragdoll_collide = true;
    assert_eq!(trace_point(&mut state, &world, 5.0, 5.0), Some(false));
    assert_eq!(state.i2.to_bits(), 0.0_f64.to_bits());
    state.ragdoll_collide = false;
    assert_eq!(trace_point(&mut state, &world, 5.0, 5.0), Some(true));
}
