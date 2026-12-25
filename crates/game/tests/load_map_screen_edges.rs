//! Hand-built checks of the screen edges the map loader resets:
//! `reset_blood_overlays`, called at 10639, and the fade at
//! 10664–10665. The loader's sampler cannot read the stage clips `pb0`
//! to `pb4`, so no capture replays them. Each expected value is the
//! original's code written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    reason = "Hand-built states compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::State;
use pb2_game::map_load::events::MapEvent;
use pb2_game::map_load::level::Level;
use pb2_game::map_load::{Checkpoint, LoadError, LoadInput, load_map_to};
use pb2_game::screen_edges::ScreenEdge;
use pb2_game::site::Site;

/// Load a map of one box up to the second pass with every edge shown at
/// opacity 0.5, in blood mode `mode`.
fn load(mode: f64, has_blood_overlays: bool) -> (State, Vec<MapEvent>, Result<(), LoadError>) {
    let mut state = State::default();
    state.hurt_feedback.psychoblood_mode = mode;
    for edge in &mut state.screen_edges.edges {
        *edge = ScreenEdge {
            visible: true,
            alpha: 0.5,
        };
    }
    let input = LoadInput {
        map_text: String::from(r#"<box x="0" y="0" w="100" h="100" m="0" />"#),
        has_blood_overlays,
        ..LoadInput::default()
    };
    let mut events = Vec::new();
    let result = load_map_to(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &input,
        (&mut || 0.0, &mut events),
        Checkpoint::SecondPass,
    );
    (state, events, result)
}

fn frames(events: &[MapEvent]) -> Vec<(f64, f64)> {
    events
        .iter()
        .filter_map(|event| match event {
            MapEvent::BloodOverlayFrame { edge, frame } => Some((*edge, *frame)),
            _ => None,
        })
        .collect()
}

/// In blood mode 3 the four edges go to frame 2, every shown edge and the
/// overlay are hidden, all five fade to 0, and `i4` ends at 4.
#[test]
fn soft_mode_hides_every_edge() {
    let (state, events, result) = load(3.0, true);
    assert_eq!(result, Ok(()));
    for edge in state.screen_edges.edges {
        assert!(!edge.visible);
        assert_eq!(edge.alpha, 0.0);
    }
    assert_eq!(
        frames(&events),
        vec![(0.0, 2.0), (1.0, 2.0), (2.0, 2.0), (3.0, 2.0)]
    );
}

/// In blood mode 2 the five edges are hidden and go to frame 2.
#[test]
fn strong_mode_hides_five_edges() {
    let (state, events, result) = load(2.0, true);
    assert_eq!(result, Ok(()));
    assert!(state.screen_edges.edges.iter().all(|edge| !edge.visible));
    assert_eq!(frames(&events).len(), 5);
}

/// Blood mode 0 leaves the edges shown, but the loader still makes them
/// transparent.
#[test]
fn mode_zero_only_fades() {
    let (state, events, result) = load(0.0, true);
    assert_eq!(result, Ok(()));
    for edge in state.screen_edges.edges {
        assert!(edge.visible);
        assert_eq!(edge.alpha, 0.0);
    }
    assert!(frames(&events).is_empty());
}

/// Without the edge clips `reset_blood_overlays` returns, and setting
/// `alpha` on the missing `pb0` throws at 10665.
#[test]
fn missing_clips_throw() {
    let (_, _, result) = load(1.0, false);
    assert_eq!(result, Err(LoadError::Thrown(Site::FadeEdges)));
}
