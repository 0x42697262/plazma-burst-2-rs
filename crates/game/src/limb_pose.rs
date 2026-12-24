//! Limb poses of a character that has not fallen flat (frame2.js:
//! 37071–37373), the fifth block inside `if(mc.hea>0)` of `PlayerLogic`:
//! the strength of the arms' turn (the global `xx`), the local player's
//! kinetic pull ([`crate::kinetic`]), the arms holding a gun or swinging
//! the psi blade ([`crate::arm_pose`]), the head rolled by an unstable
//! character, and swimming ([`crate::swim`]).
use crate::arm_pose::pose_arms;
use crate::atom::{World, slot};
use crate::contact::{Events, Player, State};
use crate::kinetic::pull_kinetic_target;
use crate::player_logic::Center;
use crate::script_value::ScriptValue;
use crate::swim::swim;
use core::f64::consts::PI;
use pb2_js_number::{js_cos, js_sin};

/// Stability above which the limbs are posed.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37071–37071
const POSED_STABILITY: f64 = -1.0;

/// Strength of the arms' turn of a fallen and of a stable or swimming
/// character.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37074–37076
const TURN_STRENGTH: (f64, f64) = (0.8, 1.0);

/// Share of the arms' turn a dying player and a dying bot keep.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37082 and 37085
const DYING_TURN_SHARE: (f64, f64) = (0.9, 0.7);

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

/// Pose the limbs of `mc`, player `player_index`, while its stability is
/// above -1. `water_friction` is the local `$0с0Мlс` (frame2.js:36301);
/// `events` receives the kinetic pull's effects. `None` where the
/// original throws or a draw is missing.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37071–37373
#[expect(
    clippy::float_cmp,
    reason = "The original compares the player index exactly"
)]
pub fn update_limb_poses(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
    water_friction: ScriptValue,
    center: &mut Center,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    if character(state, world)?.stability > POSED_STABILITY {
        let (fallen, stable) = TURN_STRENGTH;
        state.xx = fallen;
        let mover = character(state, world)?;
        if mover.stability > 0.0 || mover.inwater {
            state.xx = stable;
        }
        if mover.dying {
            let (player_share, bot_share) = DYING_TURN_SHARE;
            if mover.isplayer {
                state.xx *= player_share;
            } else {
                state.xx *= bot_share;
            }
        }
        if state.key_kinetic && player_index == state.mp_myid {
            pull_kinetic_target(state, world, events, center, clock)?;
        }
        pose_arms(state, world, player_index)?;
        if character(state, world)?.stability <= 0.0 {
            roll_head(state, world)?;
        }
        if character(state, world)?.inwater {
            swim(state, world, water_friction)?;
        }
    }
    Some(())
}

/// An unstable character's head turns about its middle, a quarter turn
/// from the aim toward its side.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37290–37306
fn roll_head(state: &State, world: &mut World) -> Option<()> {
    let speed = state.thispulspeed;
    let mover = character(state, world)?;
    let (angle, side) = (mover.ang, mover.side);
    let (head_start, head_end) = (slot(mover.b_head_start)?, slot(mover.b_head_end)?);
    let atoms = &mut world.atoms;
    *atoms.atoy.get_mut(head_end)? += js_cos(angle + PI / 2.0 * side) * speed;
    *atoms.atoy.get_mut(head_start)? -= js_cos(angle + PI / 2.0 * side) * speed;
    *atoms.atox.get_mut(head_end)? += js_sin(angle + PI / 2.0 * side) * speed;
    *atoms.atox.get_mut(head_start)? -= js_sin(angle + PI / 2.0 * side) * speed;
    Some(())
}
