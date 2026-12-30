//! The variable, explosion and var sync actions of the trigger runner
//! on hand-built triggers, for the throws no authored map reaches: a
//! map without the `var_sync` mark, a name too long to send, a region
//! or character that does not exist. The rest is replayed from the
//! `values` test map (maps/test/README.md).
use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, State};
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::level::{ActionTarget, Level, MapText, TriggerRecord};
use pb2_game::region::{Trigger, UseTarget};
use pb2_game::site::Site;
use pb2_game::trigger::events::TriggerEvent;
use pb2_game::trigger::{Clock, Game, exec_trigger};

/// `performance.now()` reads given to one run.
const STANDING_READS: usize = 64;

/// Run a trigger of one action `(type, A, B)` in a level with no
/// character, gun or region and no `var_sync` mark; the line its action
/// threw at, if it threw.
fn thrown_line(kind: f64, first: ActionTarget, second: ActionTarget) -> Option<Site> {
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
        ..World::default()
    };
    let mut level = Level {
        triggers: vec![TriggerRecord {
            actions_total: 1.0,
            actions_type: vec![kind],
            actions_target_a: vec![first],
            actions_target_b: vec![second],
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
    events.0.iter().find_map(|event| match event {
        Event::Trigger(TriggerEvent::ActionError(_, _, line)) => Some(*line),
        _ => None,
    })
}

/// Each var sync case throws without the `var_sync` mark, at its own
/// line; a name of more than 2048 characters throws first.
#[test]
fn var_sync_needs_its_mark() {
    let name = ActionTarget::Text(MapText::Text("v_a".to_owned()));
    let zero = ActionTarget::Decoded(UseTarget::Index(0.0));
    assert_eq!(
        thrown_line(223.0, name.clone(), zero.clone()),
        Some(Site::SyncKinds6)
    );
    assert_eq!(
        thrown_line(224.0, name.clone(), zero.clone()),
        Some(Site::SyncKinds12)
    );
    assert_eq!(
        thrown_line(225.0, name.clone(), zero.clone()),
        Some(Site::SyncKinds18)
    );
    assert_eq!(
        thrown_line(226.0, name.clone(), zero.clone()),
        Some(Site::SyncKinds24)
    );
    assert_eq!(
        thrown_line(227.0, name, zero.clone()),
        Some(Site::SyncKinds30)
    );
    let long = ActionTarget::Text(MapText::Text("v".repeat(2049)));
    assert_eq!(thrown_line(223.0, long, zero), Some(Site::SyncKinds2));
}

/// An explosion in a missing region throws where its middle is read; a
/// character index that no character has throws in case 351.
#[test]
fn missing_regions_and_characters_throw() {
    let strength = ActionTarget::Decoded(UseTarget::Index(3.0));
    let region = ActionTarget::Decoded(UseTarget::Index(0.0));
    let name = ActionTarget::Text(MapText::Text("v_who".to_owned()));
    assert_eq!(
        thrown_line(24.0, strength, region.clone()),
        Some(Site::ExplodeInRegion3)
    );
    assert_eq!(
        thrown_line(351.0, name, region),
        Some(Site::MoveToRegionByVariable1)
    );
}

/// Case 220 on a character that does not exist throws in
/// `set_player_scale`, where it reads the character's scale; case 70
/// throws where it reads the character that started the trigger, here
/// none (-1).
#[test]
fn missing_characters_throw_in_scale_and_teleport() {
    let character = ActionTarget::Decoded(UseTarget::Index(3.0));
    let scale = ActionTarget::Text(MapText::Text("1.5".to_owned()));
    let region = ActionTarget::Decoded(UseTarget::Index(0.0));
    assert_eq!(thrown_line(220.0, character, scale), Some(Site::SetScale3));
    assert_eq!(
        thrown_line(70.0, region.clone(), region),
        Some(Site::Initiator3)
    );
}

/// In a match, a var sync of a variable holding an array stops at the
/// send: the event holds no array. No authored map is played in a
/// match.
#[test]
fn an_array_is_not_sent() {
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
        mp_mode: true,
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
    let name = ActionTarget::Text(MapText::Text("v_a".to_owned()));
    let zero = ActionTarget::Decoded(UseTarget::Index(0.0));
    let mut level = Level {
        allow_var_sync: true,
        triggers: vec![TriggerRecord {
            actions_total: 2.0,
            actions_type: vec![354.0, 223.0],
            actions_target_a: vec![name.clone(), name],
            actions_target_b: vec![zero.clone(), zero],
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
    assert_eq!(ran, None);
    assert_eq!(
        pb2_game::trigger::stop_of(&events),
        Some((Some(223), Site::SyncKinds5))
    );
}

/// Run one trigger of the actions `(type, A, B)` in a level with no
/// character, gun or region; the state after it and what it returned.
fn run_actions(actions: &[(f64, &str, &str)]) -> (State, Events, Option<bool>) {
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
        ..World::default()
    };
    let text = |value: &str| ActionTarget::Text(MapText::Text(value.to_owned()));
    let mut level = Level {
        triggers: vec![TriggerRecord {
            actions_total: f64::from(u32::try_from(actions.len()).unwrap_or(0)),
            actions_type: actions.iter().map(|(kind, _, _)| *kind).collect(),
            actions_target_a: actions.iter().map(|(_, first, _)| text(first)).collect(),
            actions_target_b: actions.iter().map(|(_, _, second)| text(second)).collect(),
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
    (state, events, ran)
}

/// A voice part given to a method of `Object.prototype` stays on the
/// method; given to `Object.prototype` itself, which every object of the
/// page would then inherit, it stops.
#[test]
fn voice_parts_of_inherited_values() {
    let (state, _, ran) = run_actions(&[(199.0, "valueOf", "1.25")]);
    assert_eq!(ran, Some(true));
    assert_eq!(
        state.level_variables.method_properties,
        vec![(
            "valueOf",
            "volume".to_owned(),
            pb2_game::level_variables::VariableValue::Number(1.25)
        )]
    );
    let (_, events, ran) = run_actions(&[(199.0, "__proto__", "1")]);
    assert_eq!(ran, None);
    assert_eq!(
        pb2_game::trigger::stop_of(&events),
        Some((Some(199), Site::SetVoiceVolume))
    );
}
