//! Cases 146 and 147 of the trigger runner (game/scripts/actions.js:
//! 2561–2566) on a hand-built trigger started by a character: the
//! assorted and fighters maps' triggers are started by their timer, with
//! no starter, where the cases throw (target/custom-trigger57,
//! target/custom-trigger58), so the starter's login and name are pinned
//! here.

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
            clock: Clock(&|| 0.0),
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
