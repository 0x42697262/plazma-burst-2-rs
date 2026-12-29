//! Every case label of the trigger runner's `switch` (0 to 559) on a
//! hand-built trigger: a label `pb2_game::trigger::is_case_translated`
//! does not list stops at its first line of the original, a listed one
//! runs past it. This keeps the coverage tools' list
//! (`cargo run -p pb2_game --example campaign_actions -- <folder>`) equal
//! to the runner.
use pb2_game::atom::World;
use pb2_game::contact::{Events, State};
use pb2_game::main_timeline::FrameLabel;
use pb2_game::map_load::level::{ActionTarget, Level, MapText, TriggerRecord};
use pb2_game::region::{Timer, Trigger, UseTarget};
use pb2_game::site::Site;
use pb2_game::trigger::{Clock, Game, exec_trigger, is_case_translated, stop_of};

/// The highest case label.
const LAST_CASE: u32 = 559;

/// `performance.now()` reads given to one run.
const STANDING_READS: usize = 64;

/// Run a trigger of one action of type `case` with both targets `-1`.
fn stop_for(case: u32) -> Option<(Option<u32>, Site)> {
    let unset = ActionTarget::Decoded(UseTarget::Index(-1.0));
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
        timers: vec![Some(Timer::default())],
        ..World::default()
    };
    let mut level = Level {
        triggers: vec![TriggerRecord {
            actions_total: 1.0,
            actions_type: vec![f64::from(case)],
            actions_target_a: vec![unset.clone()],
            actions_target_b: vec![unset],
            uid: MapText::Text("#t".to_owned()),
            ..TriggerRecord::default()
        }],
        ..Level::default()
    };
    let mut events = Events::default();
    exec_trigger(
        &mut Game {
            state: &mut state,
            world: &mut world,
            level: &mut level,
            events: &mut events,
            clock: Clock(&|| 0.0, None),
        },
        &UseTarget::Index(0.0),
    );
    stop_of(&events)
}

/// The first line of each untranslated label: where an unlisted label
/// stops. A label no case has runs the `default` and does not stop. Every
/// label with a case is translated now: none stops.
#[test]
fn every_case_label_is_translated() {
    let mut untranslated_stops = 0;
    for case in 0..=LAST_CASE {
        let stop = stop_for(case);
        let stops_at_first_line = matches!(stop, Some((Some(kind), _)) if kind == case)
            && stop.is_some_and(|(_, line)| pb2_game::trigger::case_first_line(case) == Some(line));
        if is_case_translated(case) {
            assert!(
                !stops_at_first_line,
                "case {case} is listed but stops at {stop:?}"
            );
        } else if pb2_game::trigger::case_first_line(case).is_some() {
            assert!(
                stops_at_first_line,
                "case {case} is not listed but ran: {stop:?}"
            );
            untranslated_stops += 1;
        } else {
            assert_eq!(stop, None, "label {case} has no case");
        }
    }
    assert_eq!(untranslated_stops, 0);
}
