//! Regions used from `player_logic` (frame2.js:33720–33839), on worlds
//! built by hand.
#![cfg(feature = "physics")]

use pb2_game::atom::{Atoms, World};
use pb2_game::contact::{Event, Events, Player, Sound, State};
use pb2_game::player_logic::player_logic;
use pb2_game::region::{Region, Timer, Trigger, UseTarget};
use pb2_game::script_value::ScriptValue;

/// Atoms of two characters, which share indices 0 to 7 in these worlds.
const ATOMS: usize = 16;

fn character(index: f64) -> Player {
    Player {
        io: true,
        isplayer: index == 0.0,
        hea: 100.0,
        hmax: 100.0,
        incar: -1.0,
        hunt: -1.0,
        curwea: -1.0,
        char: 1.0,
        team: 1.0,
        position_horizontal: 50.0,
        position_vertical: 100.0,
        b_toe: Some(1.0),
        b_leg1: Some(2.0),
        b_leg2: Some(3.0),
        b_arm1: Some(4.0),
        b_arm2: Some(5.0),
        b_head_start: Some(6.0),
        b_head_end: Some(7.0),
        idd: index,
        b_body: Some(0.0),
        b_brk1: Some(0.0),
        b_brk2: Some(0.0),
        ..Player::default()
    }
}

/// The atoms sit at the characters' position (50, 100): a character of
/// stability 0 takes its toe's position and its legs' height
/// (frame2.js:36882–36883), which leaves it in place.
fn world(players: u32, place: Region) -> World {
    let zeros = vec![0.0; ATOMS];
    World {
        atoms: Atoms {
            ax: vec![50.0; ATOMS],
            ay: vec![100.0; ATOMS],
            atox: zeros.clone(),
            atoy: zeros,
            atim: vec![ScriptValue::Number(0.0); ATOMS],
            ..Atoms::default()
        },
        mens: (0..players)
            .map(|index| character(f64::from(index)))
            .collect(),
        regions: vec![place],
        ..World::default()
    }
}

/// The local player draws the hunt scan chance each call
/// (frame2.js:33902); this draw starts no scan.
const SCAN_DRAW: f64 = 0.5;

fn state(players: f64) -> State {
    State {
        playerstotal: players,
        regionstotal: 1.0,
        gspeed: 1.0,
        gspeed2: 1.0,
        global_regen_delay: 1.0,
        render_min_x: -1000.0,
        render_max_x: 1000.0,
        render_min_y: -1000.0,
        render_max_y: 1000.0,
        g_minx: -1000.0,
        g_maxx: 1000.0,
        g_miny: -1000.0,
        g_maxy: 1000.0,
        trigger_player_initiator: -1.0,
        draws: [SCAN_DRAW; 4].into(),
        ..State::default()
    }
}

fn region(use_on: f64, uses_timer: bool) -> Region {
    Region {
        position_horizontal: 0.0,
        position_vertical: 0.0,
        width: 100.0,
        height: 100.0,
        use_on,
        use_target: UseTarget::Index(0.0),
        play_sound: true,
        uses_timer,
        has_button: true,
    }
}

/// The events of the blocks before the appearance (frame2.js:37485–37835),
/// whose redraw, health bar and skin events `player_appearance.rs` pins.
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
fn a_region_starts_its_timer() {
    let mut world = world(1, region(4.0, true));
    world.timers = vec![Some(Timer::default())];
    let mut state = state(1.0);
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
        world.timers,
        vec![Some(Timer {
            enabledd: true,
            ..Timer::default()
        })]
    );
    assert_eq!(state.trigger_player_initiator.to_bits(), 0.0_f64.to_bits());
    assert_eq!(
        state.i2.to_bits(),
        0.0_f64.to_bits(),
        "the pushers loop (frame2.js:35948) reuses i2 after the regions"
    );
}

#[test]
fn missing_timer_throws_while_e_is_undefined() {
    let mut world = world(1, region(4.0, true));
    let mut state = state(1.0);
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
fn feet_must_be_41_units_inside() {
    let mut place = region(4.0, true);
    place.position_vertical = 59.0;
    let mut world = world(1, place);
    world.timers = vec![Some(Timer::default())];
    let mut state = state(1.0);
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
        world.timers,
        vec![Some(Timer {
            enabledd: false,
            ..Timer::default()
        })]
    );
}

#[test]
fn a_button_needs_the_use_key_and_sounds_and_shows_its_state() {
    let mut world = world(1, region(1.0, true));
    world.timers = vec![Some(Timer::default())];
    world.triggers = vec![Some(Trigger {
        enabledd: true,
        maxcalls: -1.0,
    })];
    let mut state = state(1.0);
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
        world.timers,
        vec![Some(Timer {
            enabledd: false,
            ..Timer::default()
        })]
    );
    state.key_pick = true;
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
    assert!(!state.key_pick);
    assert_eq!(
        world.timers,
        vec![Some(Timer {
            enabledd: true,
            ..Timer::default()
        })]
    );
    assert_eq!(
        without_appearance(events.0),
        vec![
            Event::PlaySound(Sound::TSwitch2, 50.0, 50.0),
            Event::RegionButton(0.0, 2.0),
            Event::GuiFrame(0.0, 1.0)
        ]
    );
}

#[test]
fn an_unresolved_target_throws_at_its_trigger() {
    let mut place = region(1.0, true);
    place.use_target = UseTarget::Name("#door".to_owned());
    let mut world = world(1, place);
    let mut state = state(1.0);
    state.key_pick = true;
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

/// A region of rule 4 runs its trigger; a disabled trigger runs no
/// action and keeps its calls.
#[test]
fn a_disabled_trigger_runs_nothing() {
    let mut world = world(1, region(4.0, false));
    world.triggers = vec![Some(Trigger::default())];
    let mut state = state(1.0);
    state.main_timeline_frame = pb2_game::main_timeline::FrameLabel::Gaming.frame();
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
    assert_eq!(world.triggers, vec![Some(Trigger::default())]);
    assert_eq!(state.trigger_player_initiator.to_bits(), 0.0_f64.to_bits());
}

/// The teammate is a turret (`botaction` 4), so the bot control
/// (frame2.js:33949), which writes `i4` itself, leaves the count alone.
/// The contacts of each living character clear `ok2` afterwards
/// (frame2.js:36073), so the timer shows whether it held.
#[test]
fn rule_seven_counts_the_team_inside() {
    let mut world = world(2, region(7.0, true));
    if let Some(teammate) = world.mens.get_mut(1) {
        teammate.botaction = 4.0;
    }
    world.timers = vec![Some(Timer::default())];
    let mut state = state(2.0);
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
    assert!(!state.ok2);
    assert_eq!(state.i4.to_bits(), 2.0_f64.to_bits());
    assert_eq!(
        world.timers,
        vec![Some(Timer {
            enabledd: true,
            ..Timer::default()
        })]
    );
    if let Some(teammate) = world.mens.get_mut(1) {
        teammate.position_horizontal = 500.0;
    }
    world.timers = vec![Some(Timer::default())];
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
    assert!(!state.ok2);
    assert_eq!(state.i4.to_bits(), 1.0_f64.to_bits());
    assert_eq!(world.timers, vec![Some(Timer::default())]);
}
