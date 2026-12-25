//! The game loop after its world step: in multiplayer the local player
//! is shown and kept alive in the list, the simulation's time is
//! measured, and the white screen flash fades.
use crate::atom::{World, slot};
use crate::contact::State;

/// Opacity of the local player's clip, and of a ghost.
const PLAYER_ALPHA: (f64, f64) = (1.0, 0.5);

/// Milliseconds of simulation and frame time above which the simulation
/// is behind.
const STRESS_MILLISECONDS: f64 = 40.0;

/// Opacity above which the white flash restarts at 1, and its fade per
/// frame.
const WHITNESS_FADE: (f64, f64, f64) = (2.0, 1.0, 0.05);

/// The local player of multiplayer, unless a spectator, is in use,
/// shown, opaque (half for a living ghost) and not counting toward its
/// removal.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn show_my_player(state: &State, world: &mut World) -> Option<()> {
    if state.mp_mode {
        if !state.mp_spectator {
            let (opaque, ghost) = PLAYER_ALPHA;
            let me = slot(state.mp_myid)?;
            world.mens.get_mut(me)?.io = true;
            world.mens.get_mut(me)?.visible = true;
            let player = world.mens.get_mut(me)?;
            if player.dead || !player.is_ghost {
                player.alpha = opaque;
            } else {
                player.alpha = ghost;
            }
            world.mens.get_mut(me)?.deadtim = 0.0;
        }
    }
    Some(())
}

/// The simulation's milliseconds `c_sim_rt` since the frame start, the
/// stress flag, and the time stamp `c_sim_rt2` for the next frame; then
/// the white flash fades and the global `xx` is 0. `clock` is `getTimer()`,
/// read twice.
#[expect(
    clippy::needless_bool_assign,
    reason = "Keep the original's two assignments"
)]
pub fn measure_simulation(state: &mut State, clock: &mut impl FnMut() -> f64) {
    state.c_sim_rt = clock() - state.c_sim_rt;
    if state.c_sim_rt + state.c_sim_rt2 > STRESS_MILLISECONDS {
        state.c_sim_stress = true;
    } else {
        state.c_sim_stress = false;
    }
    state.c_sim_rt2 = clock();
    fade_whitness(state);
    state.xx = 0.0;
}

/// The white flash `whitness` fades by 0.05 a frame and hides at 0;
/// above 2 it restarts at 1.
fn fade_whitness(state: &mut State) {
    let (restart_above, restart_at, step) = WHITNESS_FADE;
    if state.whitness_visible {
        if state.whitness_alpha > restart_above {
            state.whitness_alpha = restart_at;
        }
        if state.whitness_alpha > 0.0 {
            state.whitness_alpha -= step;
        } else {
            state.whitness_alpha = 0.0;
            state.whitness_visible = false;
        }
    }
}
