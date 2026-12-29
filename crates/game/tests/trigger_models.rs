//! The character model actions of the trigger runner on hand-built
//! triggers, for the throws no authored map reaches without stopping
//! its own trigger: a character that does not exist and a model `int`
//! cannot read. The rest is replayed from the `models` test map
//! (maps/test/README.md).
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
/// character; the line its action threw at, if it threw.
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

/// A missing character throws where its first property is written; a
/// model that is `undefined` throws in `int` first.
#[test]
fn missing_characters_and_models_throw() {
    let character = ActionTarget::Decoded(UseTarget::Index(3.0));
    let model = ActionTarget::Decoded(UseTarget::Index(4.0));
    let undefined = ActionTarget::Text(MapText::Undefined);
    assert_eq!(
        thrown_line(58.0, character.clone(), model.clone()),
        Some(Site::SetCharacter3)
    );
    assert_eq!(
        thrown_line(164.0, character.clone(), model.clone()),
        Some(Site::SetHeadModel2)
    );
    assert_eq!(
        thrown_line(167.0, character.clone(), undefined),
        Some(Site::SetLegModels2)
    );
    assert_eq!(
        thrown_line(318.0, character, model),
        Some(Site::MakeUnhittable2)
    );
}
