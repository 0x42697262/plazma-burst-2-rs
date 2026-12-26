//! The stage's listener of the game's timer lists on hand-built states.
//! In single player nothing translated puts an entry in either list
//! (multiplayer respawns, retries and reports do, and the pause menu), so
//! no capture holds one: V8 coverage of the captures shows only the loops
//! running over empty lists on every dispatch. These pin which entries
//! leave, which call runs and in which order.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    reason = "Hand-built states, compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, Player, State};
use pb2_game::integration::Gun;
use pb2_game::map_load::level::Level;
use pb2_game::respawn::{Timeout, TimeoutCall};
use pb2_game::timeouts::run_timeouts;

/// A respawn timer due at `time`.
fn timer(time: f64) -> Timeout {
    Timeout {
        call: TimeoutCall::SpawnGunsLater,
        time,
    }
}

/// A living local player, and a lying gun of the one respawn slot.
fn scene() -> (State, World, Level) {
    let state = State {
        gunstotal: 1.0,
        ..State::default()
    };
    let world = World {
        mens: vec![Player {
            hea: 100.0,
            ..Player::default()
        }],
        guns: vec![Gun {
            picken_by: -1.0,
            wep: 3.0,
            ..Gun::default()
        }],
        ..World::default()
    };
    let level = Level {
        dm_slots_on_spawn: vec![pb2_game::level_variables::VariableValue::Number(3.0)],
        dm_max_guns_on_spawn: 3.0,
        ..Level::default()
    };
    (state, world, level)
}

/// Entries due at the clock leave their list, a cancelled one too; a
/// later one stays, in either list; the anti-tamper check ends the pass.
#[test]
fn due_entries_leave_and_later_ones_stay() {
    let (mut state, mut world, mut level) = scene();
    state.key_grab = true;
    state.respawn.timeouts = vec![timer(100.0), timer(-1.0), timer(300.0), timer(200.0)];
    state.respawn.menu_timeouts = vec![timer(250.0), timer(150.0)];
    let mut events = Events::default();
    let ran = run_timeouts(&mut state, &mut world, &mut level, &mut events, &mut || {
        200.0
    });
    assert_eq!(ran, Some(()));
    assert_eq!(state.respawn.timeouts, [timer(300.0)]);
    assert_eq!(state.respawn.menu_timeouts, [timer(250.0)]);
    assert_eq!(events.0, [Event::TamperSnapshot]);
}

/// A due entry runs its call: the respawn timer of a living player
/// brings the slot's gun, which takes a random draw. With none left the
/// call stops, so the pass does; a cancelled entry before it runs
/// nothing and leaves, the entry after it stays.
#[test]
fn a_due_entry_runs_its_call() {
    let (mut state, mut world, mut level) = scene();
    state.respawn.timeouts = vec![timer(-1.0), timer(100.0), timer(100.0)];
    let mut events = Events::default();
    let ran = run_timeouts(&mut state, &mut world, &mut level, &mut events, &mut || {
        100.0
    });
    assert_eq!(ran, None);
    assert_eq!(state.exception, None);
    assert_eq!(state.respawn.timeouts, [timer(100.0)]);
    assert!(events.0.is_empty());
    state.draws.push_back(0.0);
    let ran = run_timeouts(&mut state, &mut world, &mut level, &mut events, &mut || {
        100.0
    });
    assert!(state.draws.is_empty(), "{ran:?}");
}

/// The clock is read once, before the first list: an entry is due when
/// the clock has reached its time.
#[test]
fn the_clock_is_read_once() {
    let (mut state, mut world, mut level) = scene();
    state.key_grab = true;
    state.respawn.timeouts = vec![timer(100.0), timer(101.0)];
    let mut reads = 0.0;
    let mut clock = || {
        reads += 1.0;
        99.0 + reads
    };
    let mut events = Events::default();
    let ran = run_timeouts(&mut state, &mut world, &mut level, &mut events, &mut clock);
    assert_eq!(ran, Some(()));
    assert_eq!(reads, 1.0);
    assert_eq!(state.respawn.timeouts, [timer(101.0)]);
}
