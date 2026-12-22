//! The end of the frame's world step (frame2.js:41527–41605): the red
//! screen edges fade ([`crate::screen_edges`]), a multiplayer player who
//! waits to spawn has no health, the first frame is over, and `get_fps`
//! takes the tick speeds.
use crate::atom::{World, slot};
use crate::contact::State;
use crate::fps::get_fps;
use crate::screen_edges::fade_screen_edges;

/// The edges' fade, the spawn health of multiplayer, the end of the first
/// frame and `get_fps`. `None` where `get_fps` throws, or a character is
/// missing that a shown edge or the spawn health reads.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41527–41605
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn end_world_step(
    state: &mut State,
    world: &mut World,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.playerstotal > 0.0 {
        fade_screen_edges(state, world)?;
    }
    if state.mp_mode && state.spawn {
        if !state.mp_spectator {
            world.mens.get_mut(slot(state.mp_myid)?)?.hea = 0.0;
        }
    }
    state.firstframe = false;
    get_fps(state, clock)
}
