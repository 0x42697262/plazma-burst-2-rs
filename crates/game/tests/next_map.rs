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

/// Completion with map XML restarts the level on the received map;
/// `<not_published />` moves to the custom map screen and opens the
/// alert with the requested map name.
#[test]
fn map_answer_loads_map_or_opens_not_published_alert() {
    use pb2_game::main_timeline::events::ScreenEvent;
    use pb2_game::next_map::goto_map_complete;

    let mut state = playing();
    state.main_timeline.load_input.cur_loading = "observer-y".to_owned();
    let mut events = Events::default();
    let loaded = goto_map_complete(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &mut events,
        "<box x=\"0\" />",
        &mut || 0.0,
    );
    assert_eq!(loaded, Some(()));
    assert_eq!(state.main_timeline.load_input.map_text, "<box x=\"0\" />");
    assert_eq!(state.level_end_force, LevelEnd::Restart);

    let mut missing = playing();
    missing.main_timeline.previous_frame = FrameLabel::Difficulty.frame();
    missing.main_timeline.previous_frame_label =
        pb2_game::main_timeline::PreviousLabel::Label(FrameLabel::Difficulty);
    missing.main_timeline_frame = FrameLabel::Difficulty.frame();
    missing.main_timeline.custom_map_parameter = Some("from-page".to_owned());
    go(&mut missing, "draft-map");
    assert!(missing.main_timeline.map_request_listening);
    let mut alert_events = Events::default();
    let denied = goto_map_complete(
        &mut missing,
        &mut World::default(),
        &mut Level::default(),
        &mut alert_events,
        "<not_published />",
        &mut || 0.0,
    );
    assert_eq!(denied, Some(()));
    assert_eq!(
        FrameLabel::from_frame(missing.main_timeline_frame),
        Some(FrameLabel::Custom)
    );
    assert!(missing.force_custom_map);
    assert!(
        alert_events
            .0
            .contains(&Event::Screen(ScreenEvent::MapNotPublishedAlert))
    );
    assert!(!missing.main_timeline.map_request_listening);
    assert_eq!(
        missing.main_timeline.custom_map_input.as_deref(),
        Some("from-page")
    );
    missing.main_timeline.load_input.cur_loading = "later".to_owned();
    assert_eq!(
        pb2_game::next_map::confirm_map_not_published(&mut missing),
        Some(())
    );
    assert_eq!(
        missing.main_timeline.custom_map_input.as_deref(),
        Some("later")
    );
}

/// Failure retries below 3 tries, checks the cache from 3 onward,
/// retries up to 15 tries, and then hides and rewinds the loading banner.
#[test]
fn map_failure_retries_falls_back_to_cache_and_stops_at_fifteen() {
    use pb2_game::main_timeline::events::ScreenEvent;
    use pb2_game::next_map::goto_map_failed;

    let mut state = State {
        main_timeline_frame: FrameLabel::Difficulty.frame(),
        next_map_temp: Some("missing-map".to_owned()),
        debug_mode: true,
        ..State::default()
    };
    state.main_timeline.load_input.cur_loading = "missing-map".to_owned();
    let mut first_events = Events::default();
    assert_eq!(
        goto_map_failed(
            &mut state,
            &mut World::default(),
            &mut Level::default(),
            &mut first_events,
            &mut || 0.0,
        ),
        Some(())
    );
    assert_eq!(
        state.main_timeline.load_input.map_load_tries.to_bits(),
        1.0_f64.to_bits()
    );
    assert!(
        first_events
            .0
            .contains(&Event::MapRequest("missing-map".to_owned()))
    );

    state.main_timeline.load_input.map_load_tries = 2.0;
    state
        .cached_maps
        .push(("missing-map".to_owned(), "<cached />".to_owned()));
    let mut cached_events = Events::default();
    assert_eq!(
        goto_map_failed(
            &mut state,
            &mut World::default(),
            &mut Level::default(),
            &mut cached_events,
            &mut || 0.0,
        ),
        Some(())
    );
    assert_eq!(state.main_timeline.load_input.map_text, "<cached />");
    assert_eq!(
        FrameLabel::from_frame(state.main_timeline_frame),
        Some(FrameLabel::Loading)
    );

    let mut exhausted = State {
        main_timeline_frame: FrameLabel::Menu.frame(),
        next_map_temp: Some("never-map".to_owned()),
        ..State::default()
    };
    exhausted.main_timeline.load_input.cur_loading = "never-map".to_owned();
    exhausted.main_timeline.load_input.map_load_tries = 14.0;
    let mut stop_events = Events::default();
    assert_eq!(
        goto_map_failed(
            &mut exhausted,
            &mut World::default(),
            &mut Level::default(),
            &mut stop_events,
            &mut || 0.0,
        ),
        Some(())
    );
    assert!(
        stop_events
            .0
            .contains(&Event::Screen(ScreenEvent::HideLevelTitle))
    );
    assert!(
        stop_events
            .0
            .contains(&Event::Screen(ScreenEvent::RewindLevelTitle))
    );
    assert!(
        !stop_events
            .0
            .iter()
            .any(|event| matches!(event, Event::MapRequest(_)))
    );
}

/// Case 50 in multiplayer disconnects, turns off `mp_mode`, and requests
/// the target map even when the target is numeric.
#[test]
fn trigger_case_50_disconnects_in_multiplayer_and_accepts_numeric_target() {
    use pb2_game::map_load::level::{ActionTarget, TriggerRecord};
    use pb2_game::region::{Trigger, UseTarget};
    use pb2_game::trigger::events::TriggerEvent;
    use pb2_game::trigger::{Clock, Game, exec_trigger};

    let mut state = playing();
    state.mp_mode = true;
    state.multiplayer.main_connection = Some(0);
    state
        .multiplayer
        .connections
        .push(pb2_game::multiplayer::connection::Connection::default());
    state.performance_reads = std::iter::repeat_n(0.0, 16).collect();
    let mut world = World {
        triggers: vec![Some(Trigger {
            enabledd: true,
            maxcalls: -1.0,
            region_call_flag: None,
        })],
        ..World::default()
    };
    let mut level = Level {
        triggers: vec![TriggerRecord {
            actions_total: 1.0,
            actions_type: vec![50.0],
            actions_target_a: vec![ActionTarget::Decoded(UseTarget::Index(42.0))],
            actions_target_b: vec![ActionTarget::Decoded(UseTarget::Index(0.0))],
            uid: pb2_game::map_load::level::MapText::Text("#t".to_owned()),
            ..TriggerRecord::default()
        }],
        ..Level::default()
    };
    let mut events = Events::default();
    let ran = exec_trigger(
        &mut Game {
            state: &mut state,
            world: &mut world,
            level: &mut level,
            events: &mut events,
            clock: Clock(&|| 0.0, None),
        },
        &UseTarget::Index(0.0),
    );
    assert_eq!(ran, Some(true));
    assert!(!state.mp_mode);
    assert!(state.force_custom_map);
    assert!(events.0.contains(&Event::Trigger(TriggerEvent::Disconnect)));
    assert!(state.multiplayer.sync_paused);
    assert!(state.multiplayer.message_log.first().is_some_and(|leave| {
        leave.kind.to_bits()
            == pb2_game::multiplayer::MessageType::JoinMatch
                .number()
                .to_bits()
            && leave.parts.get(1).map(String::as_str) == Some("-1")
    }));
    assert!(events.0.contains(&Event::MapRequest("42".to_owned())));
}

/// Map replies are tasks, not synchronous effects of the request. A
/// failure during play consumes the listeners without retrying.
#[test]
fn map_loader_dispatches_only_while_listening() {
    use pb2_game::next_map::dispatch_map_answer;
    let mut state = playing();
    let mut events = Events::default();
    let mut answer = |state: &mut State, text: Option<&str>| {
        dispatch_map_answer(
            state,
            &mut World::default(),
            &mut Level::default(),
            &mut events,
            text,
            &mut || 0.0,
        )
    };
    go(&mut state, "next");
    assert_eq!(answer(&mut state, None), Some(()));
    assert!(!state.main_timeline.map_request_listening);
    assert_eq!(answer(&mut state, Some("stale")), Some(()));
    assert!(state.main_timeline.load_input.map_text.is_empty());
    go(&mut state, "retry");
    assert_eq!(answer(&mut state, Some("loaded")), Some(()));
    assert_eq!(answer(&mut state, Some("duplicate")), Some(()));
    assert_eq!(state.main_timeline.load_input.map_text, "loaded");
    assert!(!state.main_timeline.map_request_listening);
    assert!(events.0.is_empty());
}
