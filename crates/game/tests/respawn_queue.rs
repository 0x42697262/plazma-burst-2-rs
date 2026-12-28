//! The answer of the server's respawn queue on hand-built states: which
//! answers start a search, with which budget, and the distance test the
//! search scores with. The search itself is replayed against a match
//! capture (`replay_respawn_queue_answer`, `tests/replay_on_enter_frame.rs`).
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    reason = "Hand-built states, compared exactly as the original computes"
)]

use pb2_game::contact::State;
use pb2_game::map_load::level::Level;
use pb2_game::multiplayer::connection::Connection;
use pb2_game::physics::is_closer_than;
use pb2_game::respawn::queue::answer_respawn_queue;
use pb2_game::respawn::{RESPAWN_QUEUE_ACCEPTED, TimeoutCall};

/// The clock of the answer.
const NOW: f64 = 5000.0;

/// A level waiting for the answer of its request, with a lobby
/// connection of `ping`.
fn waiting(ping: Option<f64>) -> (State, Level) {
    let mut state = State {
        g_minx: -100.0,
        g_maxx: 500.0,
        ..State::default()
    };
    if let Some(ping) = ping {
        state.multiplayer.connections = vec![Connection {
            ping,
            ..Connection::default()
        }];
        state.multiplayer.lobby_connection = Some(0);
    }
    let level = Level {
        frame_guard: true,
        load_count: 3.0,
        ..Level::default()
    };
    (state, level)
}

#[test]
fn an_answer_of_a_level_that_was_left_does_nothing() {
    let (mut state, mut level) = waiting(Some(50.0));
    answer_respawn_queue(&mut state, &mut level, 2.0, Some("x"), &mut || NOW);
    assert!(level.frame_guard);
    assert!(state.respawn.searches.is_empty());
    assert!(state.respawn.timeouts.is_empty());
}

#[test]
fn a_refusal_lets_a_later_frame_ask_again() {
    for answer in [Some("x"), None] {
        let (mut state, mut level) = waiting(Some(50.0));
        answer_respawn_queue(&mut state, &mut level, 3.0, answer, &mut || NOW);
        assert!(!level.frame_guard);
        assert!(state.respawn.searches.is_empty());
    }
}

#[test]
fn without_a_connection_the_answer_stops_with_the_guard_kept() {
    let (mut state, mut level) = waiting(None);
    answer_respawn_queue(
        &mut state,
        &mut level,
        3.0,
        Some(RESPAWN_QUEUE_ACCEPTED),
        &mut || NOW,
    );
    assert!(level.frame_guard);
    assert!(state.respawn.searches.is_empty());
}

#[test]
fn an_acceptance_starts_the_search_in_a_timer_of_no_delay() -> Result<(), &'static str> {
    let (mut state, mut level) = waiting(Some(50.0));
    answer_respawn_queue(
        &mut state,
        &mut level,
        3.0,
        Some(RESPAWN_QUEUE_ACCEPTED),
        &mut || NOW,
    );
    let search = state.respawn.searches.first().ok_or("none")?;
    assert_eq!(search.started, NOW);
    assert_eq!(search.deadline, NOW + 350.0);
    assert_eq!(search.columns, 20.0);
    assert_eq!(search.load_count, 3.0);
    let timer = state.respawn.timeouts.first().ok_or("none")?;
    assert_eq!(timer.call, TimeoutCall::RespawnSearch(search.handle));
    assert_eq!(timer.time, NOW);
    assert!(level.frame_guard);
    Ok(())
}

#[test]
fn a_slow_connection_leaves_the_search_100_ms() -> Result<(), &'static str> {
    let (mut state, mut level) = waiting(Some(1000.0));
    answer_respawn_queue(
        &mut state,
        &mut level,
        3.0,
        Some(RESPAWN_QUEUE_ACCEPTED),
        &mut || NOW,
    );
    assert_eq!(
        state.respawn.searches.first().ok_or("none")?.deadline,
        NOW + 100.0
    );
    Ok(())
}

#[test]
fn the_distance_test_is_strict() {
    assert!(is_closer_than(0.0, 0.0, 3.0, 3.9, 5.0));
    assert!(!is_closer_than(0.0, 0.0, 3.0, 4.0, 5.0));
    assert!(!is_closer_than(f64::NAN, 0.0, 0.0, 0.0, 5.0));
}
