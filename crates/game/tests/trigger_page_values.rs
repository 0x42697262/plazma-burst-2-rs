//! Cases 422, 463 and 510 of the trigger runner on hand-built triggers: a
//! chat line said as a character, the chat input's state and the number
//! of drawings of the last second.

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, Player, State};
use pb2_game::level_variables::{VariableValue, read_variable};
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::character::CharacterRecord;
use pb2_game::map_load::level::{ActionTarget, Level, MapText, TriggerRecord};
use pb2_game::region::{Trigger, UseTarget};
use pb2_game::trigger::events::TriggerEvent;
use pb2_game::trigger::{Clock, Game, exec_trigger};

/// `performance.now()` reads given to one run.
const STANDING_READS: usize = 64;

/// A text target.
fn text(value: &str) -> ActionTarget {
    ActionTarget::Text(MapText::Text(value.to_owned()))
}

/// One trigger of one action, with two characters of teams 12 and 3.
fn scene(kind: f64, first: &str, second: &str) -> (State, World, Level) {
    let state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
        ..State::default()
    };
    let world = World {
        triggers: vec![Some(Trigger {
            enabledd: true,
            maxcalls: -1.0,
            region_call_flag: None,
        })],
        mens: [12.0, 3.0]
            .into_iter()
            .map(|team| Player {
                team,
                io: true,
                ..Player::default()
            })
            .collect(),
        ..World::default()
    };
    let level = Level {
        triggers: vec![TriggerRecord {
            actions_total: 1.0,
            actions_type: vec![kind],
            actions_target_a: vec![text(first)],
            actions_target_b: vec![text(second)],
            uid: MapText::Text("#t".to_owned()),
            ..TriggerRecord::default()
        }],
        characters: vec![CharacterRecord::default(), CharacterRecord::default()],
        ..Level::default()
    };
    (state, world, level)
}

/// Run the trigger.
fn run(state: &mut State, world: &mut World, level: &mut Level) -> (Option<bool>, Events) {
    let mut events = Events::default();
    let ran = exec_trigger(
        &mut Game {
            state,
            world,
            level,
            events: &mut events,
            clock: Clock(&|| 0.0, None),
        },
        &UseTarget::Index(0.0),
    );
    (ran, events)
}

/// The variable `name` after the run, `None` where it cannot be read.
fn variable(state: &State, name: &str) -> Option<VariableValue> {
    read_variable(&state.level_variables, name)
}

/// Case 510: the variable is the number of drawing starts kept.
#[test]
fn the_frame_count_is_the_drawings_of_the_last_second() {
    let (mut state, mut world, mut level) = scene(510.0, "f", "0");
    state.render_frame_starts = [10.0, 20.0, 30.0].into_iter().collect();
    let (ran, _) = run(&mut state, &mut world, &mut level);
    assert_eq!(ran, Some(true));
    assert_eq!(variable(&state, "f"), Some(VariableValue::Number(3.0)));
}

/// Case 463: 0 with the box hidden, 1 with its label at frame 1, else 2.
#[test]
fn the_chat_input_reads_hidden_everyone_or_team() {
    for (shown, frame, expected) in [(false, 2.0, 0.0), (true, 1.0, 1.0), (true, 2.0, 2.0)] {
        let (mut state, mut world, mut level) = scene(463.0, "c", "0");
        state.chat_input.box_shown = shown;
        state.chat_input.box_mode_frame = frame;
        let (ran, _) = run(&mut state, &mut world, &mut level);
        assert_eq!(ran, Some(true));
        assert_eq!(variable(&state, "c"), Some(VariableValue::Number(expected)));
    }
}

/// The chat lines of the run.
fn chat_lines(events: &Events) -> Vec<String> {
    events
        .0
        .iter()
        .filter_map(|event| match event {
            Event::ChatLineText(_, line) => Some(line.clone()),
            _ => None,
        })
        .collect()
}

/// Whether the run's action threw.
fn threw(events: &Events) -> bool {
    events
        .0
        .iter()
        .any(|event| matches!(event, Event::Trigger(TriggerEvent::ActionError(..))))
}

/// Case 422: the chat name escaped, in the team's color (team 12 has
/// one, team 3 none), then the text with the variables written in.
#[test]
fn a_chat_line_is_said_as_a_character() {
    for (character, color) in [("0", "#fe0000"), ("1", "#78DBE2")] {
        let (mut state, mut world, mut level) = scene(422.0, "hi v_x", character);
        pb2_game::level_variables::write_variable(
            &mut state,
            pb2_game::site::Site::SayAsCharacter,
            "v_x".to_owned(),
            VariableValue::Number(5.0),
        );
        for record in &mut level.characters {
            record.chat_name = Some(VariableValue::Text("<b>".to_owned()));
        }
        let (ran, events) = run(&mut state, &mut world, &mut level);
        assert_eq!(ran, Some(true));
        assert_eq!(
            chat_lines(&events),
            vec![format!(
                "<font color=\"{color}\">&lt;b&gt;</font><font color=\"#FFFFFF\">: hi 5</font>"
            )]
        );
    }
}

/// Case 422 throws for a character that does not exist and for a chat
/// name that is not a text (none given, a number).
#[test]
fn a_chat_line_of_no_character_or_no_text_name_throws() {
    let cases = [
        ("2", None),
        ("0", None),
        ("0", Some(VariableValue::Number(4.0))),
    ];
    for (character, chat_name) in cases {
        let (mut state, mut world, mut level) = scene(422.0, "hi", character);
        for record in &mut level.characters {
            record.chat_name.clone_from(&chat_name);
        }
        let (ran, events) = run(&mut state, &mut world, &mut level);
        assert_eq!(ran, Some(true), "{character} {chat_name:?}");
        assert!(threw(&events), "{character} {chat_name:?}");
        assert!(chat_lines(&events).is_empty());
    }
}
