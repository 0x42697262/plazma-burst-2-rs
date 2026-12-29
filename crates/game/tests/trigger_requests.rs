//! Case 169 of the trigger runner on hand-built triggers: the oracle
//! refuses every request a page makes to a server other than its own, so
//! no capture can run the case's request (the displays map,
//! target/custom-trigger91, leaves it out).

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, State};
use pb2_game::level_variables::{VariableValue, read_variable, write_variable};
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::level::{ActionTarget, Level, MapText, TriggerRecord};
use pb2_game::region::{Trigger, UseTarget};
use pb2_game::site::Site;
use pb2_game::trigger::events::TriggerEvent;
use pb2_game::trigger::{Clock, Game, MapUrlAnswer, answer_map_url_request, exec_trigger};

/// `performance.now()` reads given to one run.
const STANDING_READS: usize = 64;

/// Run case 169 with A naming `url` and B naming `answer`.
fn request(state: &mut State) -> Events {
    let text = |value: &str| ActionTarget::Text(MapText::Text(value.to_owned()));
    state.main_timeline_frame = FrameLabel::Gaming.frame();
    state.performance_reads = std::iter::repeat_n(0.0, STANDING_READS).collect();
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
            actions_type: vec![169.0],
            actions_target_a: vec![text("url")],
            actions_target_b: vec![text("answer")],
            uid: MapText::Text("#t".to_owned()),
            ..TriggerRecord::default()
        }],
        ..Level::default()
    };
    let mut events = Events::default();
    let ran = exec_trigger(
        &mut Game {
            state,
            world: &mut world,
            level: &mut level,
            events: &mut events,
            clock: Clock(&|| 0.0, None),
        },
        &UseTarget::Index(0.0),
    );
    assert_eq!(ran, Some(true));
    events
}

/// A player asks: the answer's variable holds `"loading..."`, the request
/// names it, the URL variable's value, the map, the login and the guest
/// flag; the page's data and each error then reach the variable.
#[test]
fn a_map_url_request_loads_into_its_variable() {
    let mut state = State {
        mp_map_name: "map".to_owned(),
        def_login: "someone".to_owned(),
        mp_mode: true,
        guest_access: true,
        ..State::default()
    };
    write_variable(
        &mut state,
        Site::SetVariable,
        "url".to_owned(),
        VariableValue::Text("https://example.invalid/m".to_owned()),
    );
    let events = request(&mut state);
    assert_eq!(
        read_variable(&state.level_variables, "answer"),
        Some(VariableValue::Text("loading...".to_owned()))
    );
    assert!(events.0.iter().any(|event| *event
        == Event::Trigger(TriggerEvent::MapUrlRequest {
            variable: "answer".to_owned(),
            url: VariableValue::Text("https://example.invalid/m".to_owned()),
            map_id: "map".to_owned(),
            login: "someone".to_owned(),
            as_guest: true,
        })));
    for (answer, held) in [
        (MapUrlAnswer::Data("a map".to_owned()), "a map"),
        (MapUrlAnswer::SecurityError, "error 1"),
        (MapUrlAnswer::InputError, "error 3"),
    ] {
        answer_map_url_request(&mut state, "answer".to_owned(), answer);
        assert_eq!(
            read_variable(&state.level_variables, "answer"),
            Some(VariableValue::Text(held.to_owned()))
        );
    }
}

/// A spectator asks for nothing: the variable holds `"error 5"`.
#[test]
fn a_spectator_gets_error_5() {
    let mut state = State {
        mp_spectator: true,
        ..State::default()
    };
    let events = request(&mut state);
    assert_eq!(
        read_variable(&state.level_variables, "answer"),
        Some(VariableValue::Text("error 5".to_owned()))
    );
    assert!(
        !events
            .0
            .iter()
            .any(|event| matches!(event, Event::Trigger(TriggerEvent::MapUrlRequest { .. })))
    );
}
