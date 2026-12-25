//! The wall hit of one pass: a projectile whose step hit a box or door
//! ends its step at the hit point and makes the closure `has_wall_hit`,
//! which the pass runs later: rockets, reflectors and plasma vanish, a
//! reflector throws sparks, a bullet ricochets or goes through the wall
//! ([`bullet`]), a rail bounces or stops ([`rail`]).
use crate::atom::World;
use crate::bullet_logic::kinds::{BULLET, PLASMA, ROCKET, SWORD};
use crate::bullet_logic::pass::Pass;
use crate::bullet_logic::walls::NO_SIDE;
use crate::contact::{Events, State};
use crate::effect::effect;
use crate::projectile::{projectile, projectile_mut, tracked};

pub(crate) mod bullet;
pub(crate) mod rail;

/// Effect kind of a reflector's flash where it hits.
const REFLECTOR_FLASH_KIND: f64 = 1.0;

/// Effect kind of the debris a reflector throws back.
const REFLECTOR_DEBRIS_KIND: f64 = 8.0;

/// Share of the speed the debris starts back from the hit point.
const DEBRIS_BACK_OFF: f64 = 0.1;

/// Debris speed per unit of speed and power.
pub(crate) const DEBRIS_SPEED: f64 = 0.06;

/// Below this power a projectile that hit a wall vanishes.
pub(crate) const MIN_POWER: f64 = 0.4;

/// `rotation=-90-atan2(spx,spy)/PI*180`: the angle the clip faces along
/// its speed.
pub(crate) const ROTATION_OFFSET: f64 = -90.0;

/// Degrees in half a turn.
pub(crate) const HALF_TURN_DEGREES: f64 = 180.0;

/// The projectile's step ends where it hit: `nx, ny` become `rx, ry`,
/// and the closure `has_wall_hit` that [`run_wall_hit`] translates is
/// made. `None` where the original throws (a missing projectile, or
/// `rx`, `ry` not finite, which the guarded `nx`, `ny` refuse).
pub(crate) fn prepare_wall_hit(
    state: &mut State,
    world: &mut World,
    pass: &mut Pass,
) -> Option<()> {
    if pass.side != NO_SIDE {
        projectile_mut(world, pass.index)?.nx = tracked(state, pass.rx.to_number())?;
        projectile_mut(world, pass.index)?.ny = tracked(state, pass.ry.to_number())?;
        pass.has_wall_hit = true;
    }
    Some(())
}

/// The closure `has_wall_hit` made by [`prepare_wall_hit`], run by the
/// pass later: it reads `rx`, `ry` and the side from `pass` as they are
/// when it runs. `None` where the original throws.
pub(crate) fn run_wall_hit(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
) -> Option<()> {
    let cclass = projectile(world, pass.index)?.cclass;
    if cclass == ROCKET || cclass == SWORD || cclass == PLASMA {
        projectile_mut(world, pass.index)?.visible = false;
    }
    if projectile(world, pass.index)?.cclass == SWORD {
        hit_reflector(state, world, events, pass)?;
    }
    if projectile(world, pass.index)?.cclass == BULLET {
        bullet::hit_bullet(state, world, events, pass)?;
    }
    rail::hit_rail(state, world, events, pass)?;
    Some(())
}

/// A reflector flashes where it hit and throws three pieces of debris
/// back along its speed.
fn hit_reflector(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
) -> Option<()> {
    let hit_horizontal = pass.rx.to_number();
    let hit_vertical = pass.ry.to_number();
    let power = projectile(world, pass.index)?.power;
    effect(
        state,
        world,
        events,
        hit_horizontal,
        hit_vertical,
        REFLECTOR_FLASH_KIND,
        power,
        0.0,
    )?;
    throw_debris(state, world, events, pass)?;
    throw_debris(state, world, events, pass)?;
    throw_debris(state, world, events, pass)?;
    Some(())
}

/// One piece of a reflector's debris.
fn throw_debris(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
) -> Option<()> {
    let bullet = projectile(world, pass.index)?;
    let (speed_horizontal, speed_vertical, power) = (bullet.spx, bullet.spy, bullet.power);
    effect(
        state,
        world,
        events,
        pass.rx.to_number() - speed_horizontal * DEBRIS_BACK_OFF,
        pass.ry.to_number() - speed_vertical * DEBRIS_BACK_OFF,
        REFLECTOR_DEBRIS_KIND,
        -speed_horizontal * power * DEBRIS_SPEED,
        -speed_vertical * power * DEBRIS_SPEED,
    )
}
