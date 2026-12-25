//! A projectile's step: water slows it, then it moves by its speed times
//! `thispulspeed`, ages, and hides once older than its life.
use crate::atom::World;
use crate::bullet_logic::events::BulletEvent;
use crate::bullet_logic::kinds::{BULLET, HAND_GRENADE, LAUNCHED_GRENADE, ROCKET};
use crate::bullet_logic::pass::Pass;
use crate::contact::{Event, Events, State};
use crate::projectile::{projectile, projectile_mut, tracked};
use crate::script_value::ScriptValue;

/// Speed factor of a bullet in water.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28696–28696
const BULLET_WATER_SPEED: f64 = 0.3;

/// Speed factor of a rocket in water.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28702–28702
const ROCKET_WATER_SPEED: f64 = 0.5;

/// Share of gravity a grenade in water still falls by.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28706–28706
const GRENADE_WATER_GRAVITY: f64 = 0.5;

/// Speed a grenade in water keeps per tick, times `thispulspeed`.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28707–28708
const GRENADE_WATER_DRAG: f64 = 0.9;

/// Share of the speed `nx`, `ny` lead the position by.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28744–28745
const LEAD_SHARE: f64 = 0.1;

/// Ticks past its life a projectile another player owns and the server
/// numbers stays visible.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28767–28767
const REMOTE_EXTRA_LIFE: f64 = 90.0;

/// In water, a bullet moves at 0.3 and a rocket at 0.5 of
/// `thispulspeed`; a grenade falls by half gravity and keeps 0.9 of its
/// speed times `thispulspeed`. `None` where the projectile is missing.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:28690–28710
pub(crate) fn water_drag(state: &mut State, world: &mut World, pass: &mut Pass) -> Option<()> {
    let index = pass.index;
    if projectile(world, index)?.inwater.is_truthy() {
        if projectile(world, index)?.cclass == BULLET {
            state.thispulspeed *= BULLET_WATER_SPEED;
        }
        if projectile(world, index)?.cclass == ROCKET {
            state.thispulspeed *= ROCKET_WATER_SPEED;
        }
        let cclass = projectile(world, index)?.cclass;
        if cclass == LAUNCHED_GRENADE || cclass == HAND_GRENADE {
            let bullet = projectile_mut(world, index)?;
            bullet.spy -= state.gravity * GRENADE_WATER_GRAVITY * state.thispulspeed;
            bullet.spx *= GRENADE_WATER_DRAG * state.thispulspeed;
            bullet.spy *= GRENADE_WATER_DRAG * state.thispulspeed;
        }
    }
    Some(())
}

/// The step: `lx`, `ly` keep `nx`, `ny`; the position moves by the
/// speed times `thispulspeed` and `nx`, `ny` lead it by a tenth of the
/// speed; the clip shows on the first step; the projectile ages by
/// `thispulspeed` and past its life hides, or, when another player owns
/// it and the server numbers it, 90 ticks later. `None` where the
/// projectile is missing or a position is not finite (the tracked
/// properties throw).
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:28736–28771
#[expect(
    clippy::float_cmp,
    clippy::collapsible_else_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn step(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
) -> Option<()> {
    let index = pass.index;
    let bullet = projectile_mut(world, index)?;
    bullet.flight.lx = ScriptValue::Number(bullet.nx);
    bullet.flight.ly = ScriptValue::Number(bullet.ny);
    bullet.position_horizontal = tracked(
        state,
        bullet.position_horizontal + bullet.spx * state.thispulspeed,
    )?;
    bullet.position_vertical = tracked(
        state,
        bullet.position_vertical + bullet.spy * state.thispulspeed,
    )?;
    bullet.nx = tracked(state, bullet.position_horizontal + bullet.spx * LEAD_SHARE)?;
    bullet.ny = tracked(state, bullet.position_vertical + bullet.spy * LEAD_SHARE)?;
    if bullet.life == 0.0 {
        events.push(Event::Bullet(BulletEvent::ShowClip(index)));
    }
    let bullet = projectile_mut(world, index)?;
    bullet.life += state.thispulspeed;
    if bullet.life > bullet.maxbulletlife {
        if bullet.network_id.strictly_equals(ScriptValue::Undefined)
            || bullet.master == state.mp_myid
        {
            bullet.visible = false;
        } else {
            if bullet.life > bullet.maxbulletlife + REMOTE_EXTRA_LIFE {
                bullet.visible = false;
            }
        }
    }
    Some(())
}
