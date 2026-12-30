//! The heal and starter actions of the trigger runner on hand-built
//! triggers with no character, where each throws: case 79 reads the
//! starter's place, 254 the starter's `io` and 255 character A's `io`.
//! The rest is replayed from the `heals` test map
//! (maps/test/README.md).
#![expect(clippy::indexing_slicing, reason = "Hand-built worlds of fixed size")]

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
/// character and no region, started by nobody (-1); the line its action
/// threw at, if it threw.
fn thrown_line(kind: f64, first: ActionTarget, second: ActionTarget) -> Option<Site> {
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
        trigger_player_initiator: -1.0,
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

/// No starter and no character: case 79 throws where it reads the
/// starter's `x`, 254 where it reads the starter's `io`, 255 where it
/// reads character A's `io`.
#[test]
fn missing_characters_throw() {
    let index = ActionTarget::Decoded(UseTarget::Index(2.0));
    let amount = ActionTarget::Text(MapText::Text("10".to_owned()));
    assert_eq!(
        thrown_line(79.0, index.clone(), amount.clone()),
        Some(Site::CenterRegionOnStarter3)
    );
    assert_eq!(
        thrown_line(254.0, amount.clone(), index.clone()),
        Some(Site::HealStarter1)
    );
    assert_eq!(thrown_line(255.0, index, amount), Some(Site::Heal2));
}

/// Run a trigger of `actions` with character 0 (at (100, 200), health
/// `health` of 100, `dying`) and region 0 (40 by 60) started by
/// character 0; the state, world and events after it.
fn run_started(actions: &[(f64, &str, &str)], health: f64) -> (State, World, Events) {
    let text = |value: &str| ActionTarget::Text(MapText::Text(value.to_owned()));
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
        trigger_player_initiator: 0.0,
        ..State::default()
    };
    let mut world = World {
        triggers: vec![Some(Trigger {
            enabledd: true,
            maxcalls: -1.0,
            region_call_flag: None,
        })],
        mens: vec![pb2_game::contact::Player {
            io: true,
            hea: health,
            hmax: 100.0,
            dying: true,
            position_horizontal: 100.0,
            position_vertical: 200.0,
            ..pb2_game::contact::Player::default()
        }],
        regions: vec![pb2_game::region::Region {
            width: 40.0,
            height: 60.0,
            ..pb2_game::region::Region::default()
        }],
        ..World::default()
    };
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
    assert_eq!(ran, Some(true));
    (state, world, events)
}

/// Case 254 heals the starter by `parseFloat(A)` up to its most health,
/// and a gain to 30 or more ends its dying; case 79 then centers region
/// 0 on it, the loop index taking the starter.
#[test]
fn the_starter_is_healed_and_a_region_centered_on_it() {
    let (state, world, _) = run_started(&[(254.0, "25", "0"), (79.0, "0", "0")], 20.0);
    assert_eq!(world.mens[0].hea.to_bits(), 45.0_f64.to_bits());
    assert!(!world.mens[0].dying);
    assert_eq!(state.action_loop_index.to_bits(), 0.0_f64.to_bits());
    assert_eq!(
        world.regions[0].position_horizontal.to_bits(),
        80.0_f64.to_bits()
    );
    assert_eq!(
        world.regions[0].position_vertical.to_bits(),
        170.0_f64.to_bits()
    );
    let (_, world, _) = run_started(&[(254.0, "5", "0")], 20.0);
    assert_eq!(world.mens[0].hea.to_bits(), 25.0_f64.to_bits());
    assert!(world.mens[0].dying, "25 is below 30");
}

/// A starter at its most health is not healed and case 254 skips the
/// rest of the trigger: case 79 after it does not run.
#[test]
fn a_starter_at_full_health_skips_the_rest() {
    let (_, world, _) = run_started(&[(254.0, "25", "0"), (79.0, "0", "0")], 100.0);
    assert_eq!(world.mens[0].hea.to_bits(), 100.0_f64.to_bits());
    assert_eq!(
        world.regions[0].position_horizontal.to_bits(),
        0.0_f64.to_bits()
    );
}
