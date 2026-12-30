//! The gun actions of the trigger runner on hand-built triggers, for the throws no authored map
//! reaches: a gun or region that does not exist, and what no sample shows. The rest is replayed
//! from the `gun_moves` test map (maps/test/README.md).
use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, State};
use pb2_game::integration::{Gun, PlainObject};
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::level::{ActionTarget, Level, MapText, TriggerRecord};
use pb2_game::region::{Trigger, UseTarget};
use pb2_game::script_value::ScriptValue;
use pb2_game::site::Site;
use pb2_game::trigger::events::TriggerEvent;
use pb2_game::trigger::{Clock, Game, exec_trigger};

/// `performance.now()` reads given to one run.
const STANDING_READS: usize = 64;

/// Run a trigger of one action `(type, A, B)` in a level with no gun and
/// no region; the line its action threw at, if it threw.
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

/// A missing gun throws where its first property is read or written:
/// `picken_by` in case 15, `wep` in case 78, `sou` in case 260 on either
/// branch, `projectile_scale` in cases 301 and 302.
#[test]
fn missing_guns_throw() {
    let gun = ActionTarget::Decoded(UseTarget::Index(2.0));
    let region = ActionTarget::Decoded(UseTarget::Index(0.0));
    let silent = ActionTarget::Text(MapText::Text("null".to_owned()));
    let sound = ActionTarget::Text(MapText::Text("sfx".to_owned()));
    let undefined = ActionTarget::Text(MapText::Undefined);
    assert_eq!(
        thrown_line(15.0, gun.clone(), region.clone()),
        Some(Site::MoveToRegion5)
    );
    assert_eq!(thrown_line(78.0, gun.clone(), region), Some(Site::SetSlot3));
    assert_eq!(
        thrown_line(260.0, gun.clone(), silent),
        Some(Site::SetSound2)
    );
    assert_eq!(
        thrown_line(260.0, gun.clone(), sound),
        Some(Site::SetSound3)
    );
    assert_eq!(
        thrown_line(301.0, gun.clone(), undefined.clone()),
        Some(Site::SetProjectileScale)
    );
    assert_eq!(
        thrown_line(302.0, gun, undefined),
        Some(Site::SetProjectileScaleFromVariable)
    );
}

/// A missing region throws in case 259 where its position is written.
#[test]
fn missing_regions_throw() {
    let region = ActionTarget::Decoded(UseTarget::Index(1.0));
    let character = ActionTarget::Decoded(UseTarget::Index(0.0));
    assert_eq!(
        thrown_line(259.0, region, character),
        Some(Site::CenterOnCharacterAim4)
    );
}

/// Cases 306, 287 and 296 on a gun that does not exist: 306 throws where
/// it writes `len2`; 287 makes the class's clip, then
/// `make_gun_by_class` reads a property of `undefined` and the runner
/// catches it at the case. A model that is not a string makes nothing:
/// no throw.
#[test]
fn length_and_rebuild_of_missing_guns() {
    let gun = ActionTarget::Decoded(UseTarget::Index(2.0));
    let length = ActionTarget::Text(MapText::Text("5".to_owned()));
    let pistol = ActionTarget::Text(MapText::Text("gun_pistol".to_owned()));
    let undefined = ActionTarget::Text(MapText::Undefined);
    assert_eq!(
        thrown_line(306.0, gun.clone(), length),
        Some(Site::SetGunLength1)
    );
    assert_eq!(
        thrown_line(287.0, gun.clone(), pistol),
        Some(Site::RebuildGun2)
    );
    assert_eq!(thrown_line(287.0, gun.clone(), undefined.clone()), None);
    assert_eq!(thrown_line(296.0, gun, undefined), None);
}

/// Case 306 on the plain object a thrown grenade leaves: it gets `len2`,
/// and `re_connect(undefined, undefined, undefined, 0, NaN, -1)` gives
/// every constraint array the property `"undefined"`, which the samples
/// cannot show: `JSON` of an array drops it.
#[test]
fn a_plain_object_gets_its_length_and_the_arrays_their_undefined() {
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
        guns: vec![Gun {
            plain_object: Some(PlainObject::default()),
            ..Gun::default()
        }],
        ..World::default()
    };
    let mut level = Level {
        triggers: vec![TriggerRecord {
            actions_total: 1.0,
            actions_type: vec![306.0],
            actions_target_a: vec![ActionTarget::Decoded(UseTarget::Index(0.0))],
            actions_target_b: vec![ActionTarget::Text(MapText::Text("7.5".to_owned()))],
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
    assert!(events.0.is_empty());
    assert_eq!(
        world.guns.first().and_then(|gun| gun.plain_object.clone()),
        Some(PlainObject {
            len2: Some(7.5),
            ..PlainObject::default()
        })
    );
    let named = world.chains.at_undefined;
    assert_eq!(
        named.map(|found| (found.ch_p, found.ch_c, found.chdef.is_nan())),
        Some((None, None, true))
    );
    assert_eq!(
        named.map(|found| (found.chdamp, found.chtypa, found.chio)),
        Some((1.0, 0.0, ScriptValue::Boolean(true)))
    );
    assert!(world.chains.ch_p.is_empty());
}
