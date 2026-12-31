//! Cases 146 and 147 of the trigger runner on a hand-built trigger
//! started by a character out of play, with a login: the starters map
//! (target/custom-trigger67) starts them for characters in play, whose
//! offline login is empty.

use pb2_game::atom::World;
use pb2_game::contact::{Events, Player, State};
use pb2_game::level_variables::{VariableValue, read_variable};
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::character::CharacterRecord;
use pb2_game::map_load::level::{ActionTarget, Level, MapText, TriggerRecord};
use pb2_game::region::{Trigger, UseTarget};
use pb2_game::trigger::{Clock, Game, exec_trigger};

/// `performance.now()` reads given to one run.
const STANDING_READS: usize = 64;

/// Cases 146 and 147 started by character 1, which is out of play:
/// variables `l` and `v` take its login and name all the same.
#[test]
fn the_starter_name_is_stored() {
    let text = |value: &str| ActionTarget::Text(MapText::Text(value.to_owned()));
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
        trigger_player_initiator: 1.0,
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
            actions_total: 2.0,
            actions_type: vec![146.0, 147.0],
            actions_target_a: vec![text("l"), text("v")],
            actions_target_b: vec![text("0"), text("0")],
            uid: MapText::Text("#t".to_owned()),
            ..TriggerRecord::default()
        }],
        characters: vec![
            CharacterRecord::default(),
            CharacterRecord {
                login_name: "proxy_login".to_owned(),
                nickname: "Proxy".to_owned(),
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
    assert_eq!(
        read_variable(&state.level_variables, "l"),
        Some(VariableValue::Text("proxy_login".to_owned()))
    );
    assert_eq!(
        read_variable(&state.level_variables, "v"),
        Some(VariableValue::Text("Proxy".to_owned()))
    );
}

/// Cases 182 and 183 with a killer, character 1: variables `l` and `v`
/// take its login and name; with killer 2, which does not exist, 182
/// throws into the runner's `catch` and the trigger ends. The maths map
/// (target/custom-trigger72) runs them with no killer only: a killer
/// is set where a character's death runs a trigger.
#[test]
fn the_killer_name_is_stored() {
    let text = |value: &str| ActionTarget::Text(MapText::Text(value.to_owned()));
    let run = |killer: f64| {
        let mut state = State {
            main_timeline_frame: FrameLabel::Gaming.frame(),
            performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
            trigger_player_killer: killer,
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
                actions_total: 2.0,
                actions_type: vec![182.0, 183.0],
                actions_target_a: vec![text("l"), text("v")],
                actions_target_b: vec![text("0"), text("0")],
                uid: MapText::Text("#t".to_owned()),
                ..TriggerRecord::default()
            }],
            characters: vec![
                CharacterRecord::default(),
                CharacterRecord {
                    login_name: "proxy_login".to_owned(),
                    nickname: "Proxy".to_owned(),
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
        (ran, state)
    };
    let (ran, state) = run(1.0);
    assert_eq!(ran, Some(true));
    assert_eq!(
        read_variable(&state.level_variables, "l"),
        Some(VariableValue::Text("proxy_login".to_owned()))
    );
    assert_eq!(
        read_variable(&state.level_variables, "v"),
        Some(VariableValue::Text("Proxy".to_owned()))
    );
    let (ran, state) = run(2.0);
    assert_eq!(ran, Some(true));
    assert_eq!(
        read_variable(&state.level_variables, "l"),
        Some(VariableValue::Undefined)
    );
}

/// Case 262 hides the energy bar (`nrg.visible=false`): the next tick's
/// bars leave it as it was, and `xx` keeps the health share; case 261
/// shows it again and the tick updates it.
#[test]
#[expect(clippy::float_cmp, reason = "The original's shares compared exactly")]
fn a_hidden_energy_bar_is_not_updated() {
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        performance_reads: std::iter::repeat_n(0.0, STANDING_READS).collect(),
        energy: 50.0,
        energy_max: 200.0,
        ..State::default()
    };
    let mut world = World {
        triggers: vec![Some(Trigger {
            enabledd: true,
            maxcalls: -1.0,
            region_call_flag: None,
        })],
        mens: vec![Player {
            hea: 65.0,
            hmax: 130.0,
            incar: -1.0,
            ..Player::default()
        }],
        ..World::default()
    };
    let zero = || ActionTarget::Text(MapText::Text("0".to_owned()));
    let mut level = Level {
        triggers: vec![TriggerRecord {
            actions_total: 1.0,
            actions_type: vec![262.0],
            actions_target_a: vec![zero()],
            actions_target_b: vec![zero()],
            uid: MapText::Text("#t".to_owned()),
            ..TriggerRecord::default()
        }],
        ..Level::default()
    };
    let mut events = Events::default();
    let run = |state: &mut State, world: &mut World, level: &mut Level, events: &mut Events| {
        exec_trigger(
            &mut Game {
                state,
                world,
                level,
                events,
                clock: Clock(&|| 0.0, None),
            },
            &UseTarget::Index(0.0),
        )
    };
    assert_eq!(
        run(&mut state, &mut world, &mut level, &mut events),
        Some(true)
    );
    assert!(!state.hud.energy_visible);
    assert!(!state.allow_timeshift);
    let mut locals = pb2_game::frame::FrameLocals::default();
    assert_eq!(
        pb2_game::hud::update_bars(&mut state, &world, &mut locals),
        Some(())
    );
    assert_eq!(state.xx, 0.5);
    assert_eq!(state.hud.energy_scale, 1.0);
    assert_eq!(state.hud.energy_text, 0.0);
    if let Some(record) = level.triggers.first_mut() {
        record.actions_type = vec![261.0];
    }
    state.performance_reads = std::iter::repeat_n(0.0, STANDING_READS).collect();
    assert_eq!(
        run(&mut state, &mut world, &mut level, &mut events),
        Some(true)
    );
    assert!(state.hud.energy_visible);
    assert_eq!(
        pb2_game::hud::update_bars(&mut state, &world, &mut locals),
        Some(())
    );
    assert_eq!(state.xx, 0.25);
    assert_eq!(state.hud.energy_scale, 0.25);
    assert_eq!(state.hud.energy_text, 50.0);
}
