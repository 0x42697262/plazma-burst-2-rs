//! The start of one pass of `bullet_logic`'s inner loop: the projectile
//! is remembered for the shooter's checks, a rail's water ticks run down
//! and the pass's speed factor `thispulspeed` is chosen.
use crate::atom::World;
use crate::bullet_logic::kinds::{RAIL, REFLECTOR};
use crate::bullet_logic::pass::Pass;
use crate::bullet_logic::register::register_possible_bullet;
use crate::contact::{Events, State, js_max};
use crate::projectile::{projectile, projectile_mut};

/// Lowest `netcode` at which the server synchronizes projectiles; below
/// it each pass is remembered for the shooter's checks.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28444–28444
const SYNCED_NETCODE: f64 = 3.0;

/// Start pass `pass.index` of a projectile: remember it below netcode 3
/// in multiplayer, take one water tick from a rail, and set
/// `thispulspeed` to 1 for a rail or a reflector, else to the owner's
/// game speed. The `let` locals of 28442 and 28452–28454 are
/// [`Pass::new`], made by the caller. `clock` is `getTimer()`. `None`
/// where the original throws on a missing projectile.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:28441–28460
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn start_pass(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let index = pass.index;
    if state.mp_mode && state.netcode < SYNCED_NETCODE {
        register_possible_bullet(state, world, events, index, clock)?;
    }
    if projectile(world, index)?.cclass == RAIL {
        let bullet = projectile_mut(world, index)?;
        bullet.water_ticks = js_max(0.0, bullet.water_ticks - 1.0);
    }
    let bullet = projectile(world, index)?;
    if bullet.cclass == RAIL || bullet.cclass == REFLECTOR {
        state.thispulspeed = 1.0;
    } else {
        let speed = if bullet.master == state.mp_myid {
            state.gspeed2
        } else {
            state.gspeed
        };
        state.thispulspeed = speed;
    }
    Some(())
}
