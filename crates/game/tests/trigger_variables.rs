//! The variable actions of the trigger runner on hand-built triggers, for
//! what no authored map reaches: names a plain object inherits from
//! `Object.prototype`, a target that is a method of the map element, and a
//! jump to a trigger that does not exist. The rest is replayed from the
//! `variables` test map (maps/test/README.md).
use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, State};
use pb2_game::level_variables::{LevelVariable, LevelVariables, VariableValue};
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::level::{ActionTarget, Level, MapText, TriggerRecord};
use pb2_game::region::{Trigger, UseTarget};
use pb2_game::site::Site;
use pb2_game::trigger::events::TriggerEvent;
use pb2_game::trigger::{Clock, Game, exec_trigger, stop_of};

/// A text target.
fn text(value: &str) -> ActionTarget {
    ActionTarget::Decoded(UseTarget::Name(value.to_owned()))
}

/// A number target.
fn number(value: f64) -> ActionTarget {
    ActionTarget::Decoded(UseTarget::Index(value))
}

/// `performance.now()` reads given to one run.
const STANDING_READS: usize = 64;

/// Run a trigger of `(type, A, B)` actions with `variables`; the runner's
/// result, its events and the variables after.
fn run(
    actions: &[(f64, ActionTarget, ActionTarget)],
    variables: Vec<LevelVariable>,
) -> (Option<bool>, Events, Vec<LevelVariable>) {
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
        level_variables: LevelVariables {
            properties: variables,
            ..LevelVariables::default()
        },
        ..State::default()
    };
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
            actions_total: f64::from(u32::try_from(actions.len()).unwrap_or(0)),
            actions_type: actions.iter().map(|(kind, _, _)| *kind).collect(),
            actions_target_a: actions.iter().map(|(_, first, _)| first.clone()).collect(),
            actions_target_b: actions
                .iter()
                .map(|(_, _, second)| second.clone())
                .collect(),
            uid: MapText::Text("#t".to_owned()),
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
    (ran, events, state.level_variables.properties)
}

/// `__proto__` takes no number or text (its setter ignores them), a name
/// such as `toString` reads the method of `Object.prototype`, which a
/// variable then holds, and the other names of `Object.prototype` become
/// own variables when set.
#[test]
fn inherited_names() {
    let (ran, _, variables) = run(&[(100.0, text("__proto__"), number(5.0))], Vec::new());
    assert_eq!(ran, Some(true));
    assert!(variables.is_empty());
    let (ran, _, variables) = run(&[(125.0, text("a"), text("toString"))], Vec::new());
    assert_eq!(ran, Some(true));
    assert_eq!(
        variables.first().map(|variable| &variable.value),
        Some(&VariableValue::Inherited(
            pb2_game::level_variables::Inherited::Method("toString")
        ))
    );
    let (ran, _, variables) = run(
        &[
            (100.0, text("valueOf"), text("x")),
            (125.0, text("a"), text("valueOf")),
        ],
        Vec::new(),
    );
    assert_eq!(ran, Some(true));
    assert_eq!(
        variables
            .last()
            .map(|variable| (variable.name.as_str(), &variable.value)),
        Some(("a", &VariableValue::Text("x".to_owned())))
    );
}

/// A target the loader copied from a method of the map element names a
/// variable by its source text, which is not kept: the action stops.
#[test]
fn a_method_target_stops() {
    let (ran, events, _) = run(
        &[(100.0, ActionTarget::Text(MapText::Method), number(1.0))],
        Vec::new(),
    );
    assert_eq!(ran, None);
    assert_eq!(stop_of(&events), Some((Some(100), Site::SetVariable)));
}

/// `undefined+number` is NaN; a number variable adds; case 363 to a
/// trigger that does not exist is reported, and the runner goes on.
#[test]
fn sums_and_a_missing_jump() {
    let (ran, events, variables) = run(
        &[
            (104.0, text("a"), text("b")),
            (100.0, text("b"), number(2.0)),
            (104.0, text("b"), text("b")),
            (363.0, number(7.0), number(-1.0)),
            (100.0, text("never"), number(1.0)),
        ],
        Vec::new(),
    );
    assert_eq!(ran, Some(true));
    let value_of = |name: &str| {
        variables
            .iter()
            .find(|variable| variable.name == name)
            .map(|variable| variable.value.clone())
    };
    assert!(matches!(value_of("a"), Some(VariableValue::Number(found)) if found.is_nan()));
    assert_eq!(value_of("b"), Some(VariableValue::Number(4.0)));
    assert_eq!(value_of("never"), None);
    assert!(
        events
            .0
            .contains(&Event::Trigger(TriggerEvent::TriggerNotFound))
    );
}

/// Cases 184 and 185 store `"Empty"` for a character not in the match
/// (`io` false), which the authored maps, whose characters all play, do
/// not reach.
#[test]
fn a_character_not_in_the_match_is_empty() {
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
        ..State::default()
    };
    let mut world = World {
        triggers: vec![Some(Trigger {
            enabledd: true,
            maxcalls: -1.0,
            region_call_flag: None,
        })],
        mens: vec![pb2_game::contact::Player::default()],
        ..World::default()
    };
    let mut level = Level {
        triggers: vec![TriggerRecord {
            actions_total: 2.0,
            actions_type: vec![184.0, 185.0],
            actions_target_a: vec![text("login"), text("name")],
            actions_target_b: vec![number(0.0), number(0.0)],
            uid: MapText::Text("#t".to_owned()),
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
    let empty = VariableValue::Text("Empty".to_owned());
    assert_eq!(
        state
            .level_variables
            .properties
            .iter()
            .map(|variable| (variable.name.as_str(), variable.value.clone()))
            .collect::<Vec<_>>(),
        vec![("login", empty.clone()), ("name", empty)]
    );
}

/// The key binds look a key name up in the plain `Keyboard` table: a name
/// it holds binds, a name it lacks binds the key `"undefined"`, and a name
/// `Object.prototype` gives (here `toString`, which the game replaces with
/// a function of its own, whose source text holds the build's identifiers)
/// would key the bind by that source text: the action stops instead.
#[test]
fn key_names_of_the_object_prototype_stop() {
    for name in ["A", "no_such_key"] {
        let (ran, events, _) = run(&[(288.0, number(0.0), text(name))], Vec::new());
        assert_eq!(ran, Some(true), "{name}");
        assert_eq!(stop_of(&events), None, "{name}");
    }
    let (ran, events, _) = run(&[(288.0, number(0.0), text("toString"))], Vec::new());
    assert_eq!(ran, None);
    assert_eq!(stop_of(&events), Some((Some(288), Site::BindKey2)));
    let (ran, events, _) = run(&[(289.0, number(0.0), text("constructor"))], Vec::new());
    assert_eq!(ran, None);
    assert_eq!(stop_of(&events), Some((Some(289), Site::BindKey4)));
}
