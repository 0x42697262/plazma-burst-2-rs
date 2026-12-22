//! Legs of a stable character in the air (frame2.js:36848–36878), the
//! other side of `if(mc.stand)` in the standing block of `PlayerLogic`
//! ([`crate::standing`]): the legs trail the speed, each clamped to a
//! leg's length, and the walk steers a little.
use crate::atom::World;
use crate::contact::{Player, State};
use crate::physics::vector_dist2_d;
use crate::standing::turn;

/// Length of a leg, in units of the scale: the leg's reach is clamped
/// to it and its hip is this high.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36852–36871
const LEG_LENGTH: f64 = 31.0;

/// Vertical speed, in units of the scale, added before the legs trail
/// it.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36851–36852
const TRAIL_SPEED_OFFSET: f64 = 5.0;

/// Share of the speed by which the legs trail it.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36851 and 36862
const TRAIL_SHARE: f64 = 0.1;

/// Height of the front leg in the air above the hip, before the speed.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36852–36852
const FRONT_LEG_RISE: f64 = 15.0;

/// Height of the back leg in the air above the hip.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36863–36863
const BACK_LEG_RISE: f64 = 10.0;

/// Pull of each leg in the air per unit of stability.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36860 and 36871
const AIR_PULL: f64 = 0.8;

/// Horizontal speed along the walk below which the walk steers in the
/// air.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36874–36874
const AIR_STEER_LIMIT: f64 = 3.0;

/// Share of the walking speed added in the air per tick.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36875–36875
const AIR_STEER: f64 = 0.4;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// Legs in the air trail the speed (the globals `u` and `v`), each
/// clamped to a leg's length (`u2`), and the walk steers a little.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36849–36877
pub(crate) fn stride_in_air(state: &mut State, world: &mut World) -> Option<()> {
    let mover = character(state, world)?;
    state.horizontal_contact = (mover.tox / mover.scale * 2.0 + mover.tox / mover.scale * 3.0)
        * (mover.toy / mover.scale + TRAIL_SPEED_OFFSET)
        * TRAIL_SHARE;
    state.vertical_contact =
        -FRONT_LEG_RISE + (mover.toy / mover.scale + TRAIL_SPEED_OFFSET) * 2.0 + LEG_LENGTH;
    clamp_leg(state);
    let mover = character(state, world)?;
    let target = (
        mover.position_horizontal + state.horizontal_contact * mover.scale,
        mover.position_vertical + (-LEG_LENGTH + state.vertical_contact) * mover.scale,
    );
    let (leg, power) = (mover.b_leg1, AIR_PULL * mover.stability);
    turn(state, world, leg, target, power)?;
    let mover = character(state, world)?;
    state.horizontal_contact =
        (-mover.tox / mover.scale * 1.0 + mover.tox / mover.scale * 3.0) * mover.toy / mover.scale
            * TRAIL_SHARE;
    state.vertical_contact = -BACK_LEG_RISE + LEG_LENGTH;
    clamp_leg(state);
    let mover = character(state, world)?;
    let target = (
        mover.position_horizontal + state.horizontal_contact * mover.scale,
        mover.position_vertical + (-LEG_LENGTH + state.vertical_contact) * mover.scale,
    );
    let (leg, power) = (mover.b_leg2, AIR_PULL * mover.stability);
    turn(state, world, leg, target, power)?;
    let speed = state.thispulspeed;
    let mover = character_mut(state, world)?;
    if mover.tox * mover.moving_speed < AIR_STEER_LIMIT {
        mover.tox += mover.moving_speed * AIR_STEER * speed;
    }
    Some(())
}

/// `u2` is the length of (`u`, `v`); beyond a leg's length both are
/// scaled down to it.
///
/// Original: statements in `$0Мpеol`, game/scripts/frame2.js:36853–36858
/// and 36864–36869
fn clamp_leg(state: &mut State) {
    state.u2 = vector_dist2_d(state.horizontal_contact, state.vertical_contact);
    if state.u2 > LEG_LENGTH {
        state.horizontal_contact /= state.u2 / LEG_LENGTH;
        state.vertical_contact /= state.u2 / LEG_LENGTH;
    }
}
