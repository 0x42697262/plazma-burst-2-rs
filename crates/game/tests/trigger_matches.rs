//! Cases 508, 157 and 158 of the trigger runner in a match, on hand-built
//! triggers: the dates map (target/custom-trigger87) plays outside a
//! match, where `slots_total` is 0 and the loop over the match's slots
//! never runs, and only a match's chat gives `user_says_id` a text; a
//! capture cannot join a match.

use pb2_game::atom::World;
use pb2_game::contact::{Events, Player, State};
use pb2_game::level_variables::{VariableValue, read_variable};
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::character::CharacterRecord;
use pb2_game::map_load::level::{ActionTarget, Level, MapText, TriggerRecord};
use pb2_game::region::{Trigger, UseTarget};
use pb2_game::trigger::{Clock, Game, exec_trigger, stop_of};

/// `performance.now()` reads given to one run.
const STANDING_READS: usize = 64;

/// Run case 508 into variable `l` with `slots_total` slots and these
/// characters' `chat_name`s.
fn list(slots_total: f64, names: Vec<Option<VariableValue>>) -> (Option<bool>, State, Events) {
    let text = |value: &str| ActionTarget::Text(MapText::Text(value.to_owned()));
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
        slots_total,
        ..State::default()
    };
    let mut world = World {
        triggers: vec![Some(Trigger {
            enabledd: true,
            maxcalls: -1.0,
            region_call_flag: None,
        })],
        mens: names.iter().map(|_| Player::default()).collect(),
        ..World::default()
    };
    let mut level = Level {
        triggers: vec![TriggerRecord {
            actions_total: 1.0,
            actions_type: vec![508.0],
            actions_target_a: vec![text("l")],
            actions_target_b: vec![text("0")],
            uid: MapText::Text("#t".to_owned()),
            ..TriggerRecord::default()
        }],
        characters: names
            .into_iter()
            .map(|chat_name| CharacterRecord {
                chat_name,
                ..CharacterRecord::default()
            })
            .collect(),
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
    (ran, state, events)
}

/// Slots 0, 2 and 3 have a name (none given, a name, a number); slot 1 is
/// `"Empty"` and slot 4 `"pending nickname..."`: the variable is the
/// text `"023"`, the empty array's `""` and each slot number added.
#[test]
fn the_named_slots_are_listed_as_one_text() {
    let names = vec![
        None,
        Some(VariableValue::Text("Empty".to_owned())),
        Some(VariableValue::Text("Proxy".to_owned())),
        Some(VariableValue::Number(7.0)),
        Some(VariableValue::Text("pending nickname...".to_owned())),
    ];
    let (ran, state, _) = list(5.0, names);
    assert_eq!(ran, Some(true));
    assert_eq!(
        read_variable(&state.level_variables, "l"),
        Some(VariableValue::Text("023".to_owned()))
    );
    assert_eq!(state.i4.to_bits(), 5.0_f64.to_bits());
}

/// Where every slot is empty the variable stays the empty array.
#[test]
fn no_named_slot_leaves_the_empty_array() {
    let (ran, state, _) = list(1.0, vec![Some(VariableValue::Text("Empty".to_owned()))]);
    assert_eq!(ran, Some(true));
    assert!(matches!(
        read_variable(&state.level_variables, "l"),
        Some(VariableValue::Array(_))
    ));
}

/// A slot past the characters throws at its `chat_name`, into the
/// runner's `catch`.
#[test]
fn a_slot_without_a_character_throws() {
    let (ran, state, events) = list(2.0, vec![None]);
    assert_eq!(ran, Some(true));
    assert_eq!(stop_of(&events), None);
    assert_eq!(
        read_variable(&state.level_variables, "l"),
        Some(VariableValue::Text("0".to_owned()))
    );
    assert_eq!(state.i4.to_bits(), 1.0_f64.to_bits());
}

/// Run case 157 into variable `l` with this `user_says_id` and two
/// characters, the second with the login `proxy`.
fn speaker_login(id: VariableValue) -> Option<VariableValue> {
    let text = |value: &str| ActionTarget::Text(MapText::Text(value.to_owned()));
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
        user_says_id: id,
        ..State::default()
    };
    let mut world = World {
        triggers: vec![Some(Trigger {
            enabledd: true,
            maxcalls: -1.0,
            region_call_flag: None,
        })],
        mens: vec![Player::default(), Player::default()],
        ..World::default()
    };
    let mut level = Level {
        triggers: vec![TriggerRecord {
            actions_total: 1.0,
            actions_type: vec![157.0],
            actions_target_a: vec![text("l")],
            actions_target_b: vec![text("0")],
            uid: MapText::Text("#t".to_owned()),
            ..TriggerRecord::default()
        }],
        characters: vec![
            CharacterRecord::default(),
            CharacterRecord {
                login_name: "proxy".to_owned(),
                ..CharacterRecord::default()
            },
        ],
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
    read_variable(&state.level_variables, "l")
}

/// A `user_says_id` that is a text, which only a match's chat gives: the
/// text of an index names the character, `length` the characters' count
/// and an inherited name a function, neither of which has a login
/// (`undefined`), and any other text nobody. No capture joins a match.
#[test]
fn a_text_speaker_id_is_a_key_of_the_arrays() {
    let text = |value: &str| VariableValue::Text(value.to_owned());
    assert_eq!(speaker_login(text("1")), Some(text("proxy")));
    assert_eq!(
        speaker_login(text("length")),
        Some(VariableValue::Undefined)
    );
    assert_eq!(
        speaker_login(text("toString")),
        Some(VariableValue::Undefined)
    );
    assert_eq!(speaker_login(text("zzz")), Some(text(".nobody")));
    assert_eq!(speaker_login(text("01")), Some(text(".nobody")));
}
