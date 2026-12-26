//! `goto_map` and `use_loaded_map_data` ([`pb2_game::next_map`]) on
//! hand-built states: the branches the `next_map` test map
//! (target/logic-trigger2) does not take, a map the page does not hold, a
//! campaign level's name, a name of an array property and the screens
//! outside a level.
#![cfg(feature = "physics")]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, LevelEnd, State};
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::level::Level;
use pb2_game::next_map::goto_map;

/// A state in a level, holding the map `c1a`.
fn playing() -> State {
    State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        cached_maps: vec![("c1a".to_owned(), "<q.map".to_owned())],
        map_id: "observer-x".to_owned(),
        ..State::default()
    }
}

/// Go to `name` from `state`.
fn go(state: &mut State, name: &str) -> (Option<()>, Events) {
    let mut events = Events::default();
    let result = goto_map(
        state,
        &mut World::default(),
        &mut Level::default(),
        &mut events,
        name,
        &mut || 0.0,
    );
    (result, events)
}

/// A held map restarts the level on it at once.
#[test]
fn a_held_map_restarts_the_level_on_it() {
    let mut state = playing();
    state.force_custom_map = true;
    state.mp_myid = 2.0;
    let (result, events) = go(&mut state, "c1a");
    assert_eq!(result, Some(()));
    assert_eq!(state.mp_map_name, "Custom Map: observer-x");
    assert_eq!(state.next_map_temp.as_deref(), Some("c1a"));
    assert_eq!(state.main_timeline.load_input.map_text, "<q.map");
    assert_eq!(state.level_end_force, LevelEnd::Restart);
    assert_eq!(state.mp_myid.to_bits(), 0.0_f64.to_bits());
    assert!(state.darkness_visible);
    assert!(
        !events
            .0
            .iter()
            .any(|event| matches!(event, Event::MapRequest(_)))
    );
}

/// Outside a custom map the name is the campaign level's number; a map
/// the page does not hold is requested and nothing else changes.
#[test]
fn another_map_is_requested() {
    let mut state = playing();
    state.campaign.cmpg_this_level = 4.0;
    let (result, events) = go(&mut state, "observer-y");
    assert_eq!(result, Some(()));
    assert_eq!(state.mp_map_name, "Level: 5");
    assert!(
        events
            .0
            .contains(&Event::MapRequest("observer-y".to_owned()))
    );
    assert_eq!(state.level_end_force, LevelEnd::Exit);
}

/// A name the array has as a property (`length`, a method) would load a
/// number or a function: it stops.
#[test]
fn an_array_property_stops() {
    for name in ["length", "push", "constructor"] {
        let mut state = playing();
        assert_eq!(go(&mut state, name).0, None, "{name}");
    }
}

/// On a screen other than the menus, the credits, the difficulty and the
/// level, a held map changes nothing.
#[test]
fn a_held_map_on_another_screen_is_ignored() {
    let mut state = playing();
    state.main_timeline_frame = FrameLabel::Equipment.frame();
    assert_eq!(go(&mut state, "c1a").0, Some(()));
    assert!(state.main_timeline.load_input.map_text.is_empty());
    assert_eq!(state.level_end_force, LevelEnd::Exit);
}
