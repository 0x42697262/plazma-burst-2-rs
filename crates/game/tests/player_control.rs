//! The local player's controls in `player_logic` and their callees
//! `alerted` and `make_happy`, on worlds built by hand.
#![cfg(feature = "physics")]

use pb2_game::atom::{Atoms, World};
use pb2_game::contact::{Event, Events, Player, State, VoiceList};
use pb2_game::player_logic::player_logic;
use pb2_game::script_value::ScriptValue;

/// Atom slots shared by every character of these worlds.
const ATOMS: usize = 8;

fn character(team: f64, position_horizontal: f64) -> Player {
    Player {
        io: true,
        isplayer: true,
        hea: 100.0,
        hmax: 100.0,
        incar: -1.0,
        hunt: -1.0,
        curwea: -1.0,
        team,
        position_horizontal,
        position_vertical: 0.0,
        voice_enemy_spotted_lines: 3.0,
        voice_enemy_down_lines: 2.0,
        voice_enemy_down_chance: ScriptValue::Undefined,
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

/// The local player, slot 0; a default character where it is missing.
fn first(world: &World) -> Player {
    world.mens.first().cloned().unwrap_or_default()
}

fn world(players: Vec<Player>) -> World {
    let zeros = vec![0.0; ATOMS];
    World {
        atoms: Atoms {
            ax: zeros.clone(),
            ay: zeros.clone(),
            atox: zeros.clone(),
            atoy: zeros,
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
        global_regen_delay: 1.0,
        game_scale: 2.0,
        game_horizontal: 10.0,
        game_vertical: 20.0,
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

/// The events of the blocks before the appearance, whose redraw, health
/// bar and skin events `player_appearance.rs` pins.
fn without_appearance(events: Vec<Event>) -> Vec<Event> {
    events
        .into_iter()
        .filter(|event| {
            !matches!(
                event,
                Event::RedrawCharacter(..)
                    | Event::LimbBones(..)
                    | Event::UpdateHealthBar(..)
                    | Event::AnimateSkin(..)
            )
        })
        .collect()
}

#[test]
fn keys_and_mouse_set_movement_and_aim() {
    let mut world = world(vec![character(1.0, 0.0)]);
    let mut state = state(1.0);
    state.key_left = true;
    state.key_right = true;
    state.key_down = true;
    state.mouse_x = 30.0;
    state.mouse_y = 60.0;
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
    let me = first(&world);
    assert_eq!(me.act_movex.to_bits(), (-1.0_f64).to_bits());
    assert_eq!(me.act_movey.to_bits(), 1.0_f64.to_bits());
    assert_eq!(me.tarx.to_bits(), 10.0_f64.to_bits());
    assert_eq!(me.tary.to_bits(), 20.0_f64.to_bits());
    assert!(!me.act_fire);
    assert!(
        state.draws.is_empty(),
        "the scan chance is drawn without fire"
    );
}

#[test]
fn the_movement_keys_are_ignored_in_match_state_two() {
    let mut world = world(vec![character(1.0, 0.0)]);
    let mut state = state(1.0);
    state.key_up = true;
    state.mp_gamestate = 2.0;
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
    assert_eq!(first(&world).act_movey.to_bits(), 0.0_f64.to_bits());
}

#[test]
fn a_new_shot_is_announced_and_skips_the_draw() {
    let mut world = world(vec![character(1.0, 0.0)]);
    let mut state = state(1.0);
    state.is_fire_held = true;
    state.mouse_x = 10.0;
    state.mouse_y = 20.0;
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
    assert!(first(&world).act_fire);
    assert_eq!(
        without_appearance(events.0),
        vec![
            Event::AnnounceShot(0.0, 0.0, 0.0),
            Event::GuiFrame(0.0, 1.0)
        ]
    );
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
    assert_eq!(
        without_appearance(events.0),
        vec![Event::GuiFrame(0.0, 1.0)],
        "only the first tick of fire announces"
    );
}

/// A clock past the 500 ms within which `say` keeps a character quiet
/// after its last line, `undefined` counting as 0.
const SAID_AT: f64 = 1000.0;

#[test]
fn an_enemy_near_the_aim_becomes_the_hunt_with_an_alert() {
    let mut world = world(vec![character(1.0, 0.0), character(2.0, 100.0)]);
    world.atoms.aactive = vec![ScriptValue::Boolean(true); 2];
    let mut state = state(2.0);
    state.is_fire_held = true;
    state.mouse_x = 10.0 + 2.0 * 90.0;
    state.mouse_y = 20.0;
    state.mp_favor_the_shooter = true;
    state.draws = [0.7].into();
    let voice = pb2_game::positioned_sound::voice_transform(&state, 0.0, 0.0);
    let mut events = Events::default();
    assert_eq!(
        player_logic(
            &mut state,
            &mut world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut events,
            &|| SAID_AT,
            0.0
        ),
        Some(())
    );
    assert_eq!(first(&world).last_say_sound, ScriptValue::Number(SAID_AT));
    assert_eq!(first(&world).hunt.to_bits(), 1.0_f64.to_bits());
    assert_eq!(first(&world).last_contact.to_bits(), 0.0_f64.to_bits());
    assert_eq!(
        without_appearance(events.0),
        vec![
            Event::Say(
                0.0,
                VoiceList::EnemySpotted,
                2.0,
                (0.0, 0.0),
                SAID_AT,
                voice
            ),
            Event::GuiFrame(0.0, 1.0),
            Event::GuiFrame(1.0, 1.0)
        ]
    );
}

#[test]
fn a_dead_hunt_is_dropped_with_a_cheer() {
    let mut enemy = character(2.0, 100.0);
    enemy.dead = true;
    let mut me = character(1.0, 0.0);
    me.hunt = 1.0;
    let mut world = world(vec![me, enemy]);
    let mut state = state(2.0);
    state.mp_mode = true;
    state.draws = [0.9].into();
    let voice = pb2_game::positioned_sound::voice_transform(&state, 0.0, 0.0);
    let mut events = Events::default();
    assert_eq!(
        player_logic(
            &mut state,
            &mut world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut events,
            &|| SAID_AT,
            0.0
        ),
        Some(())
    );
    assert_eq!(first(&world).last_say_sound, ScriptValue::Number(SAID_AT));
    assert_eq!(first(&world).hunt.to_bits(), (-1.0_f64).to_bits());
    assert_eq!(
        without_appearance(events.0),
        vec![
            Event::Say(0.0, VoiceList::EnemyDown, 1.0, (0.0, 0.0), SAID_AT, voice),
            Event::GuiFrame(0.0, 1.0),
            Event::GuiFrame(1.0, 1.0)
        ]
    );
}

#[test]
fn a_hunt_out_of_range_is_reported() {
    let mut me = character(1.0, 0.0);
    me.hunt = 5.0;
    let mut world = world(vec![me]);
    let mut state = state(1.0);
    state.mp_mode = true;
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
    assert_eq!(
        without_appearance(events.0),
        vec![Event::HuntOutOfRange(5.0), Event::GuiFrame(0.0, 1.0)]
    );
}
