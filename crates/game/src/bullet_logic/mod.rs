//! `bullet_logic` (`$еНcОсI`, frame2.js:28390–31026): each visible
//! projectile flies one tick. A rail runs many passes a tick, a strong
//! bullet two, anything else one; each pass is one run of the inner loop's
//! body (28441–31023), translated in source order by the modules below,
//! one per contiguous block of the original.
//!
//! The function's `var` locals (`i`, `i2`, `iter`, `tx`, …) are hoisted to
//! the whole call; each block that uses one assigns it before it reads it,
//! so they are locals of the Rust function of that block. The pass's `let`
//! locals are [`pass::Pass`]. The globals only this code uses are
//! [`globals::BulletGlobals`], the properties it adds to a projectile
//! [`flight::Flight`].
use crate::atom::{World, slot};
use crate::contact::{Events, State};
use crate::map_load::level::Level;
use crate::projectile::{projectile, projectile_mut};

pub(crate) mod atom_cross;
pub(crate) mod atoms;
pub(crate) mod attachments;
pub(crate) mod barrels;
pub(crate) mod blasts;
pub(crate) mod characters;
pub(crate) mod clash;
pub mod events;
pub(crate) mod finish;
pub mod flight;
pub(crate) mod fuse;
pub mod globals;
pub(crate) mod guns;
pub(crate) mod homing;
pub(crate) mod ignore;
pub(crate) mod kinds;
pub(crate) mod lamps;
pub(crate) mod limb_damage;
pub(crate) mod motion;
pub mod pass;
pub(crate) mod reflect;
pub(crate) mod register;
pub(crate) mod segment_cross;
pub(crate) mod shields;
pub(crate) mod start;
pub(crate) mod stuck;
pub(crate) mod trail;
pub(crate) mod vehicles;
pub(crate) mod wall_hit;
pub(crate) mod walls;
pub(crate) mod water;

/// How one pass of the inner loop ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PassEnd {
    /// The body ran to its end: the loop tests its condition again.
    Next,
    /// The projectile was removed and `continue $ТНOAMО` (frame2.js:31014)
    /// went on with the next projectile.
    Removed,
}

/// Move each visible projectile. `time` is the frame's time the
/// projectile clips take an interpolation sample at; `clock` is
/// `getTimer()`, called once per read of the original. `None` where the
/// original throws or reaches code not translated.
///
/// Original: `$еНcОсI`, game/scripts/frame2.js:28390–28410
/// Original: end of `$еНcОсI`, game/scripts/frame2.js:31024–31026
/// Flash: `BulletLogic`, `flash/pb2_re34_fla/MainTimeline.as:25944`
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub fn bullet_logic(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    time: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let mut i2 = 0.0;
    let mut index = 0.0;
    while index <= state.pulsmax {
        let is_visible = match world.puls.get(slot(index)?) {
            Some(Some(found)) => found.visible,
            Some(None) | None => false,
        };
        if is_visible {
            if projectile(world, index)?.power <= 0.0 {
                state.i6 = -1.0;
                projectile_mut(world, index)?.visible = false;
            }
            if projectile(world, index)?.cclass == kinds::RAIL {
                let step = if projectile(world, index)?.master == state.mp_myid {
                    state.gspeed2
                } else {
                    state.gspeed
                };
                projectile_mut(world, index)?.water_ticks += step * 1.0;
            }
            state.bullet_logic.i7 = 0.0;
            while runs_again(state, world, index)? {
                let end = run_pass(state, world, level, events, index, &mut i2, time, clock)?;
                if end == PassEnd::Removed {
                    break;
                }
                state.bullet_logic.i7 += 1.0;
            }
        }
        index += 1.0;
    }
    Some(())
}

/// The condition of the inner loop: a rail runs while it is visible and
/// out of water or has water ticks left, a reflector while it is visible;
/// anything else runs once, a bullet of power above 4 twice, and a
/// projectile showing frame 15 while it is visible.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:28411–28440
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn runs_again(state: &State, world: &World, index: f64) -> Option<bool> {
    let bullet = projectile(world, index)?;
    let i7 = state.bullet_logic.i7;
    let is_rail_running =
        bullet.cclass == kinds::RAIL && (bullet.water_ticks >= 1.0 || !bullet.inwater.is_truthy());
    Some(
        ((is_rail_running || bullet.cclass == kinds::REFLECTOR) && bullet.visible)
            || (bullet.cclass != kinds::RAIL && i7 == 0.0)
            || (bullet.power > 4.0
                && bullet.cclass == kinds::BULLET
                && i7 <= 1.0
                && bullet.visible)
            || (bullet.current_frame == 15.0 && bullet.visible),
    )
}

/// One pass of the inner loop's body, by block in source order. `i2` is
/// the function's `var i2` (frame2.js:28561), which the vehicle block reads
/// before it writes it (29628), so it flows from block to block. The
/// body is frame2.js:28441–31023; each callee cites its block.
fn run_pass(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    index: f64,
    i2: &mut f64,
    time: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<PassEnd> {
    let mut pass = pass::Pass::new(index);
    start::start_pass(state, world, events, &mut pass, clock)?;
    clash::rail_clash(state, world, events, &mut pass)?;
    clash::grenades::hit_grenades(state, world, events, &mut pass)?;
    reflect::reflect_projectiles(state, world, level, events, &mut pass)?;
    motion::water_drag(state, world, &mut pass)?;
    motion::step(state, world, events, &mut pass)?;
    stuck::follow_atom(state, world, events, &mut pass)?;
    shields::meet_shields(state, world, events, &mut pass)?;
    if walls::cross_walls(state, world, level, &mut pass)? {
        wall_hit::prepare_wall_hit(world, &mut pass)?;
        water::water_entry(state, world, events, &mut pass, i2)?;
    }
    vehicles::vehicle_hits(state, world, events, &mut pass, i2, clock)?;
    guns::gun_hits(state, world, events, &mut pass, i2)?;
    lamps::lamp_hits(state, world, events, &mut pass, i2, clock)?;
    barrels::hit_barrels(state, world, events, &pass, clock)?;
    homing::steer_homing(state, world, &pass)?;
    characters::hit_characters(state, world, events, &pass, clock)?;
    finish::finish_hits(state, world, events, &mut pass)?;
    blasts::explode(state, world, events, &mut pass, clock)?;
    fuse::fuse(state, world, level, events, &mut pass, clock)?;
    trail::trail(state, world, events, &mut pass)?;
    finish::end_pass(state, world, events, &mut pass, time)
}
