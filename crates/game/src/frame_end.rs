//! The end of the frame's world step (frame2.js:41527–41605): the red
//! screen edges fade, a multiplayer player who waits to spawn has no
//! health, the first frame is over, and `get_fps` takes the tick speeds.
//!
//! The edges are the stage clips `pb0` to `pb4`, which only the display
//! reads; `hurt_my_player` shows them ([`Event::HurtMyPlayer`]), so their
//! fade is the event [`Event::FadeScreenEdges`] with what it reads.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State};
use crate::fps::get_fps;

/// The `psychoblood_mode` values with four edges, and the one with five.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41529–41562
const EDGE_MODES: (f64, f64, f64) = (1.0, 3.0, 2.0);

/// Edge clips of the two kinds of modes.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41541, 41564
const EDGE_COUNTS: (f64, f64) = (4.0, 5.0);

/// What the fade of the screen edges reads, for the display to fade each
/// shown edge `pb0` to `pb{count-1}` as frame2.js:41542–41558 (four
/// edges) and 41565–41587 (five) do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenEdgeFade {
    /// Edges the loop goes over: 4 or 5.
    pub count: f64,
    /// `psychoblood_mode`.
    pub mode: f64,
    /// The local player's `hea`, `hmax` and `dead`; `None` where there is
    /// no character at `mp_myid`, whose read the original throws at once
    /// a shown edge reads it.
    pub player: Option<(f64, f64, bool)>,
    /// `global_regen_speed`.
    pub regen_speed: f64,
    /// `global_regen_delay`.
    pub regen_delay: f64,
    /// `death_cam` differs from `mp_myid` (loosely).
    pub watches_another: bool,
    /// `gspeed2`.
    pub gspeed2: f64,
}

/// The edges' fade, the spawn health of multiplayer, the end of the first
/// frame and `get_fps`. `None` where `get_fps` throws or a character is
/// missing.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41527–41605
///
/// # Incomplete
/// Whether an edge is shown is display state: where there is no
/// character at `mp_myid` the original throws only if an edge is shown,
/// and this goes on.
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and exact comparisons"
)]
pub fn end_world_step(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.playerstotal > 0.0 {
        let (first, third, second) = EDGE_MODES;
        let (four, five) = EDGE_COUNTS;
        let mode = state.hurt_feedback.psychoblood_mode;
        if mode == first || mode == third {
            fade_edges(state, world, events, four);
        } else if mode == second {
            fade_edges(state, world, events, five);
        }
    }
    if state.mp_mode && state.spawn {
        if !state.mp_spectator {
            world.mens.get_mut(slot(state.mp_myid)?)?.hea = 0.0;
        }
    }
    state.firstframe = false;
    get_fps(state, clock)
}

/// The loop over the edges: the global `i4` ends at `count`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41541–41559
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41564–41588
#[expect(clippy::float_cmp, reason = "The original compares with `!=`")]
fn fade_edges(state: &mut State, world: &World, events: &mut Events, count: f64) {
    let player = slot(state.mp_myid)
        .and_then(|index| world.mens.get(index))
        .map(|found| (found.hea, found.hmax, found.dead));
    events.push(Event::FadeScreenEdges(ScreenEdgeFade {
        count,
        mode: state.hurt_feedback.psychoblood_mode,
        player,
        regen_speed: state.global_regen_speed,
        regen_delay: state.global_regen_delay,
        watches_another: state.death_cam != state.mp_myid,
        gspeed2: state.gspeed2,
    }));
    state.i4 = count;
}
