//! The decorations' frame listeners after the frame handler: frame 76's
//! turning and hiding, frame 15's sprite counters and explosion.
use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, Sound, State};
use pb2_game::level_variables::VariableValue;
use pb2_game::map_load::decor::DecorRecord;
use pb2_game::map_load::level::Level;

/// A level with one listening decoration at `label`, a running game at
/// `gspeed` 1.5 and a screen from (0, 0) to (800, 400).
fn scene(label: &str) -> (State, World, Level) {
    let state = State {
        gspeed: 1.5,
        system_non_stop: true,
        screen_max_x: 800.0,
        screen_max_y: 400.0,
        ..State::default()
    };
    let record = DecorRecord {
        label: label.to_owned(),
        position_horizontal: 100.0,
        position_vertical: 100.0,
        moved_position: Some((100.0, 100.0)),
        scale_x: VariableValue::Number(1.0),
        scale_y: VariableValue::Number(1.0),
        rotation: VariableValue::Number(0.0),
        visible: true,
        alpha: 1.0,
        listening: true,
        ..DecorRecord::default()
    };
    let level = Level {
        decors: vec![record],
        decor_listener_order: vec![0],
        ..Level::default()
    };
    (state, World::default(), level)
}

/// Run the listeners once.
fn run(state: &mut State, world: &mut World, level: &mut Level) -> Events {
    let mut events = Events::default();
    let clock = || 0.0;
    assert_eq!(
        pb2_game::decor_listeners::run(state, world, level, &mut events, &clock),
        Ok(())
    );
    events
}

/// `hakase` grows its counter by 3 a tick at `gspeed` 1.5, rising and
/// tilting; past 15 it turns over and counts a turn on the screen; at
/// twelve such turns it hides and stops.
#[test]
#[expect(clippy::float_cmp, reason = "The values are exact")]
fn hakase_turns_over_and_hides() {
    let (mut state, mut world, mut level) = scene("hakase");
    run(&mut state, &mut world, &mut level);
    let record = level.decors.first().cloned().unwrap_or_default();
    assert_eq!(record.spin, Some(3.0));
    assert_eq!(record.position_vertical, 100.0 - 3.0 + 3.0 / 15.0 * 3.0);
    assert_eq!(record.rotation, VariableValue::Number(-3.0));
    for _ in 0..5 {
        run(&mut state, &mut world, &mut level);
    }
    let record = level.decors.first().cloned().unwrap_or_default();
    assert_eq!(record.spin, Some(0.0));
    assert_eq!(record.scale_x, VariableValue::Number(-1.0));
    assert_eq!(record.flips_on_screen, 1.0);
    for _ in 0..66 {
        run(&mut state, &mut world, &mut level);
    }
    let record = level.decors.first().cloned().unwrap_or_default();
    assert_eq!(record.flips_on_screen, 12.0);
    assert!(!record.visible);
    run(&mut state, &mut world, &mut level);
    assert_eq!(level.decors.first().and_then(|found| found.spin), Some(0.0));
}

/// The listener does nothing while the game is paused.
#[test]
fn a_paused_game_stops_the_listeners() {
    let (mut state, mut world, mut level) = scene("hakase");
    state.system_non_stop = false;
    run(&mut state, &mut world, &mut level);
    assert_eq!(level.decors.first().and_then(|found| found.spin), None);
}

/// `ship_noir`'s sprites count by twice `gspeed`; at 60 the ship
/// explodes once, plays its sound, and then counts by `gspeed`.
#[test]
fn the_ship_explodes_at_sixty() {
    let (mut state, mut world, mut level) = scene("ship_noir");
    state.draws = std::iter::repeat_n(0.5, 4096).collect();
    if let Some(record) = level.decors.first_mut() {
        record.ship_sprites = Some([None, None]);
        record.ship_exploded = Some(false);
    }
    let mut exploded = 0;
    for _ in 0..21 {
        let events = run(&mut state, &mut world, &mut level);
        exploded += events
            .0
            .iter()
            .filter(|event| matches!(event, Event::PlaySoundFull(Sound::ShipExplosion)))
            .count();
    }
    let record = level.decors.first().cloned().unwrap_or_default();
    assert_eq!(record.ship_exploded, Some(true));
    assert_eq!(exploded, 1);
    assert_eq!(record.ship_sprites, Some([Some(61.5), Some(61.5)]));
}
