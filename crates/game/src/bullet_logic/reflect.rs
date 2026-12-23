//! The reflector turning enemy projectiles back: a bullet near it flies
//! off along the reflector's direction and changes owner; a grenade
//! showing frame 14 is marked dead.
use crate::atom::{World, slot};
use crate::bullet_logic::clash::{is_present, master_team};
use crate::bullet_logic::ignore::is_ignored;
use crate::bullet_logic::kinds::{BULLET, SWORD};
use crate::bullet_logic::pass::Pass;
use crate::contact::{Events, State};
use crate::effect::{METAL_EFFECT, SPARK_EFFECT, effect};
use crate::map_load::level::Level;
use crate::physics::{dist2_d, vector_dist2_d};
use crate::projectile::{PLAYER_KIND, ignore_character, projectile, projectile_mut};
use crate::script_value::ScriptValue;
use core::f64::consts::PI;
use pb2_js_number::js_atan2;

/// Display frame of a grenade the reflector stops.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28638–28641
const GRENADE_FRAME: f64 = 14.0;

/// Weight of the reflector's direction in the new direction.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28650–28651
const REFLECTOR_WEIGHT: f64 = 2.0;

/// Lowest random offset of each component of the new direction.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28650–28651
const SCATTER_OFFSET: f64 = 0.15;

/// Range of the random offset of each component of the new direction.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28650–28651
const SCATTER_RANGE: f64 = 0.3;

/// Rotation of a projectile clip, in degrees, of the direction 0.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28665–28665
const ROTATION_OFFSET: f64 = 270.0;

/// Degrees in a half turn.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28665–28665
const HALF_TURN_DEGREES: f64 = 180.0;

/// Halves of the sum that gives the midpoint of the two projectiles.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28667–28668
const MIDPOINT_DIVISOR: f64 = 2.0;

/// Speed of the metal effects per unit of speed and power.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28671–28673
const SPARK_SPEED: f64 = 0.06;

/// Least `alpha` of a ghost whose reflector turned a projectile.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28678–28679
const GHOST_LEAST_ALPHA: f64 = 0.3;

/// Badge of the local player turning a projectile with a reflector.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28683–28683
const REFLECT_BADGE: f64 = 9.0;

/// A reflector turns each visible enemy bullet, or grenade showing
/// frame 14, closer than `reflect_distance` that does not ignore the
/// reflector's owner. `None` where the original throws, a draw is
/// missing or an effect fails.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:28628–28686
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn reflect_projectiles(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    pass: &mut Pass,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let index = pass.index;
    if projectile(world, index)?.cclass == SWORD {
        let mut other = 0.0;
        while other <= state.pulsmax {
            if index != other {
                if is_present(world, other) {
                    if master_team(world, other)? != master_team(world, index)? {
                        let master = projectile(world, index)?.master;
                        if !is_ignored(state, world, other, PLAYER_KIND, master)? {
                            let target = projectile(world, other)?;
                            if target.cclass == BULLET || target.current_frame == GRENADE_FRAME {
                                let reflector = projectile(world, index)?;
                                if dist2_d(
                                    reflector.position_horizontal,
                                    reflector.position_vertical,
                                    target.position_horizontal,
                                    target.position_vertical,
                                ) < level.reflect_distance
                                {
                                    if target.current_frame == GRENADE_FRAME {
                                        projectile_mut(world, other)?.dead = true;
                                    } else {
                                        turn_back(state, world, events, pass, other, clock)?;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            other += 1.0;
        }
    }
    Some(())
}

/// Bullet `other` takes the reflector's direction, scattered, at its own
/// speed and the reflector's owner; sparks fly at the midpoint, which
/// goes to `rx`, `ry`; a ghost owner shows at least at alpha 0.3; the
/// local player earns badge 9 (frame2.js:28646–28684).
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn turn_back(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
    other: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let index = pass.index;
    let reflector = projectile(world, index)?;
    state.horizontal_contact = vector_dist2_d(reflector.spx, reflector.spy);
    let target = projectile(world, other)?;
    state.vertical_contact = vector_dist2_d(target.spx, target.spy);
    let reflector = projectile(world, index)?;
    let target = projectile(world, other)?;
    let speed_horizontal = reflector.spx / state.horizontal_contact * REFLECTOR_WEIGHT
        + target.spx / state.vertical_contact
        - SCATTER_OFFSET
        + state.random()? * SCATTER_RANGE;
    projectile_mut(world, other)?.spx = speed_horizontal;
    let reflector = projectile(world, index)?;
    let target = projectile(world, other)?;
    let speed_vertical = reflector.spy / state.horizontal_contact * REFLECTOR_WEIGHT
        + target.spy / state.vertical_contact
        - SCATTER_OFFSET
        + state.random()? * SCATTER_RANGE;
    projectile_mut(world, other)?.spy = speed_vertical;
    let target = projectile(world, other)?;
    state.xx = vector_dist2_d(target.spx, target.spy);
    let target = projectile_mut(world, other)?;
    target.spx /= state.xx;
    target.spy /= state.xx;
    target.spx *= state.vertical_contact;
    target.spy *= state.vertical_contact;
    let master = projectile(world, index)?.master;
    projectile_mut(world, other)?.master = master;
    let master = projectile(world, index)?.master;
    ignore_character(state, world, other, master)?;
    let target = projectile_mut(world, other)?;
    target.rotation = ROTATION_OFFSET - js_atan2(target.spx, target.spy) / PI * HALF_TURN_DEGREES;
    let reflector = projectile(world, index)?;
    let target = projectile(world, other)?;
    pass.rx = ScriptValue::Number(
        (reflector.position_horizontal + target.position_horizontal) / MIDPOINT_DIVISOR,
    );
    pass.ry = ScriptValue::Number(
        (reflector.position_vertical + target.position_vertical) / MIDPOINT_DIVISOR,
    );
    let power = projectile(world, index)?.power;
    effect(
        state,
        world,
        events,
        pass.rx.to_number(),
        pass.ry.to_number(),
        SPARK_EFFECT,
        power,
        0.0,
    )?;
    let reflector = projectile(world, index)?;
    let forward = (
        reflector.spx * reflector.power * SPARK_SPEED,
        reflector.spy * reflector.power * SPARK_SPEED,
    );
    reflect_spark(state, world, events, pass, forward)?;
    let reflector = projectile(world, index)?;
    let forward = (
        reflector.spx * reflector.power * SPARK_SPEED,
        reflector.spy * reflector.power * SPARK_SPEED,
    );
    reflect_spark(state, world, events, pass, forward)?;
    let reflector = projectile(world, index)?;
    let backward = (
        -reflector.spx * reflector.power * SPARK_SPEED,
        -reflector.spy * reflector.power * SPARK_SPEED,
    );
    reflect_spark(state, world, events, pass, backward)?;
    let master = projectile(world, index)?.master;
    let owner = world.mens.get_mut(slot(master)?)?;
    if owner.is_ghost {
        if owner.alpha < GHOST_LEAST_ALPHA {
            owner.alpha = GHOST_LEAST_ALPHA;
        }
    }
    if projectile(world, index)?.master == state.mp_myid {
        crate::trigger::shared_clock(clock, |now| {
            crate::badge::inc_badge(state, events, now, REFLECT_BADGE)
        })?;
    }
    Some(())
}

/// One metal effect at `rx`, `ry` with the given speed
/// (frame2.js:28671–28673).
fn reflect_spark(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
    speed: (f64, f64),
) -> Option<()> {
    let (speed_horizontal, speed_vertical) = speed;
    effect(
        state,
        world,
        events,
        pass.rx.to_number(),
        pass.ry.to_number(),
        METAL_EFFECT,
        speed_horizontal,
        speed_vertical,
    )
}
