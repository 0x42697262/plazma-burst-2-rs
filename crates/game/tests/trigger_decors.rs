//! The decoration actions of the trigger runner on hand-built triggers,
//! for the throws no authored map reaches: a decoration, gun or region
//! that does not exist, and a color that is `undefined`. The rest is
//! replayed from the `decors` test map (maps/test/README.md).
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
/// decoration, gun or region; the line its action threw at, if it threw.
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

/// A missing decoration throws where its first property is written; a
/// color that is `undefined` throws where its length is read, before the
/// decoration is.
#[test]
fn missing_decorations_throw() {
    let decor = ActionTarget::Decoded(UseTarget::Index(1.0));
    let text = ActionTarget::Text(MapText::Text("hello".to_owned()));
    let color = ActionTarget::Text(MapText::Text("#ff8000".to_owned()));
    let undefined = ActionTarget::Text(MapText::Undefined);
    let number = ActionTarget::Decoded(UseTarget::Index(2.0));
    assert_eq!(
        thrown_line(231.0, decor.clone(), text),
        Some(Site::SetText2)
    );
    assert_eq!(
        thrown_line(232.0, decor.clone(), undefined.clone()),
        Some(Site::SetColor3)
    );
    assert_eq!(
        thrown_line(232.0, decor.clone(), color),
        Some(Site::SetColor4)
    );
    assert_eq!(thrown_line(232.0, decor.clone(), number.clone()), None);
    assert_eq!(
        thrown_line(233.0, decor.clone(), number.clone()),
        Some(Site::SetScale5)
    );
    assert_eq!(
        thrown_line(234.0, decor.clone(), undefined.clone()),
        Some(Site::SetScaleFromVariable5)
    );
    assert_eq!(
        thrown_line(298.0, decor.clone(), number.clone()),
        Some(Site::SetOpacity1)
    );
    assert_eq!(
        thrown_line(299.0, decor.clone(), undefined),
        Some(Site::SetOpacityFromVariable1)
    );
    assert_eq!(
        thrown_line(300.0, decor.clone(), number.clone()),
        Some(Site::FollowGun3)
    );
    assert_eq!(thrown_line(345.0, decor, number), Some(Site::MoveToRegion1));
}
