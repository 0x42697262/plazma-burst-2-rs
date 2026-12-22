//! The explosions of rockets and plasma balls in a pass of
//! `bullet_logic` (frame2.js:30602–30690): a rocket speeds up and, once
//! hidden, explodes with its sound; a hidden plasma ball explodes without
//! a sprite, with its effect and sound, and a flying BFG ball hurts
//! around it ([`plasma`]).
pub(crate) mod plasma;

use crate::atom::World;
use crate::bullet_logic::kinds::{PLASMA, ROCKET};
use crate::bullet_logic::pass::Pass;
use crate::contact::{Events, State};
use crate::projectile::{projectile, projectile_mut};
use crate::script_value::ScriptValue;
use crate::vehicle_kinds::blast::{explosion_sound, physics_explosion};
use pb2_js_number::js_pow;

/// A rocket's speed grows by this factor to the power of the step.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30604–30605
const ROCKET_ACCELERATION: f64 = 1.02;

/// Share of the speed an explosion is moved back by.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30611–30665
pub(crate) const HALF_STEP: f64 = 0.5;

/// Size, power and damage of a rocket's explosion per unit of
/// `maxpower`.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30611–30619
const ROCKET_BLAST: (f64, f64, f64) = (50.0, 5.0, 40.0);

/// Rocket and plasma explosions of the pass. `clock` is `getTimer()`,
/// read once per explosion as the time the explosion credits its hits
/// at. `None` where the original throws: a missing projectile, a hit
/// point that is not a number (frame2.js:30616, 30652), or an
/// explosion's own throw, missing draw or untranslated code.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30602–30690
pub(crate) fn explode(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if projectile(world, pass.index)?.cclass == ROCKET {
        explode_rocket(state, world, events, pass, clock)?;
    }
    if projectile(world, pass.index)?.cclass == PLASMA {
        crate::bullet_logic::blasts::plasma::explode_plasma(state, world, events, pass, clock)?;
    }
    Some(())
}

/// The hit point `rx`, `ry`; `None` where either is `undefined` or not
/// a number, where the original throws.
pub(crate) fn hit_point(pass: &Pass) -> Option<(f64, f64)> {
    if pass.rx == ScriptValue::Undefined
        || pass.rx.to_number().is_nan()
        || pass.ry == ScriptValue::Undefined
        || pass.ry.to_number().is_nan()
    {
        return None;
    }
    Some((pass.rx.to_number(), pass.ry.to_number()))
}

/// A rocket speeds up; once hidden, it explodes at its position moved
/// back half a step, or at the hit point moved back half a step, and its
/// sound plays a whole step back (frame2.js:30602–30626).
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn explode_rocket(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let step = state.thispulspeed;
    let rocket = projectile_mut(world, pass.index)?;
    rocket.spx *= js_pow(ROCKET_ACCELERATION, step);
    rocket.spy *= js_pow(ROCKET_ACCELERATION, step);
    if !projectile(world, pass.index)?.visible {
        state.expl_hurt_full = true;
        let (size, power, damage) = ROCKET_BLAST;
        if pass.side == -1.0 {
            let rocket = projectile(world, pass.index)?;
            let center = (
                rocket.position_horizontal - rocket.spx * HALF_STEP,
                rocket.position_vertical - rocket.spy * HALF_STEP,
            );
            let strength = (
                size * rocket.maxpower,
                power * rocket.maxpower * rocket.knockback_multiplier,
                damage * rocket.maxpower,
            );
            let (by, source) = (rocket.master, rocket.thisis);
            physics_explosion(state, world, events, center, strength, by, source, clock())?;
        } else {
            let (hit_horizontal, hit_vertical) = hit_point(pass)?;
            let step = state.thispulspeed;
            let rocket = projectile(world, pass.index)?;
            let center = (
                hit_horizontal - rocket.spx * HALF_STEP * step,
                hit_vertical - rocket.spy * HALF_STEP * step,
            );
            let strength = (
                size * rocket.maxpower,
                power * rocket.maxpower * rocket.knockback_multiplier,
                damage * rocket.maxpower,
            );
            let (by, source) = (rocket.master, rocket.thisis);
            physics_explosion(state, world, events, center, strength, by, source, clock())?;
        }
        state.expl_hurt_full = false;
        let step = state.thispulspeed;
        let rocket = projectile(world, pass.index)?;
        let horizontal = rocket.position_horizontal - rocket.spx * step;
        let vertical = rocket.position_vertical - rocket.spy * step;
        explosion_sound(state, world, events, horizontal, vertical)?;
    }
    Some(())
}
