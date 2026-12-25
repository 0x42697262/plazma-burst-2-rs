//! A bullet's wall hit (frame2.js:29378–29487): a spark, then a bullet
//! that grazes the wall (or a bouncing bullet, frame 38) ricochets off it
//! and loses power; any other goes through the wall when there is open
//! space within its reach behind it, throwing metal debris on both sides,
//! and vanishes otherwise.
use crate::atom::World;
use crate::bullet_logic::atoms::math_sign;
use crate::bullet_logic::events::BulletEvent;
use crate::bullet_logic::pass::Pass;
use crate::bullet_logic::wall_hit::{DEBRIS_SPEED, HALF_TURN_DEGREES, MIN_POWER, ROTATION_OFFSET};
use crate::bullet_logic::walls::{BOTTOM_SIDE, INSIDE, LEFT_SIDE, RIGHT_SIDE, TOP_SIDE};
use crate::contact::{Event, Events, Sound, State};
use crate::effect::effect;
use crate::physics::math_abs;
use crate::projectile::{projectile, projectile_mut, tracked};
use crate::trace::trace_point_no_ragdolls;
use core::f64::consts::PI;
use pb2_js_number::js_atan2;

/// Effect kind `$1cМоо.$oоopM`: a spark.
///
/// Original: `$1cМоо.$oоopM`, game/scripts/frame2.js:6055–6055
const SPARK_KIND: f64 = 1.0;

/// Effect kind `$1cМоо.$pAеоо`: metal debris.
///
/// Original: `$1cМоо.$pAеоо`, game/scripts/frame2.js:6062–6062
const METAL_KIND: f64 = 8.0;

/// A bullet grazes a wall when its speed into the wall is below its speed
/// along it divided by this.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29392–29392
const GRAZE_RATIO: f64 = 2.0;

/// `currentFrame` of a bouncing bullet, which ricochets off any wall.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29392–29405
const BOUNCING_FRAME: f64 = 38.0;

/// Power a bouncing bullet keeps at each bounce.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29408–29408
const BOUNCE_POWER_KEPT: f64 = 0.75;

/// Power a bullet keeps when it ricochets.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29424–29424
const RICOCHET_POWER_KEPT: f64 = 0.5;

/// Reach through a wall per unit of power, times
/// `weapon_penetration_factor`.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29439–29439
const REACH_PER_POWER: f64 = 0.57;

/// The longest reach through a wall, times `weapon_penetration_factor`.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29440–29441
const MAX_REACH: f64 = 0.816;

/// Step of the search for where the bullet comes out of the wall, as a
/// share of its reach.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29458–29458
const PROBE_STEP: f64 = 0.1;

/// Power a bullet keeps when it goes through a wall.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29479–29479
const PENETRATION_POWER_KEPT: f64 = 0.7;

/// A bullet hit a wall: part of the closure `$AeеolО` (see
/// [`crate::bullet_logic::wall_hit::run_wall_hit`], which cites it).
/// `xx` and `yy` keep its speeds along and into the wall, `xx` then its
/// reach through the wall.
pub(crate) fn hit_bullet(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
) -> Option<()> {
    let power = projectile(world, pass.index)?.power;
    effect(
        state,
        world,
        events,
        pass.rx.to_number(),
        pass.ry.to_number(),
        SPARK_KIND,
        power,
        0.0,
    )?;
    let bullet = projectile(world, pass.index)?;
    if pass.side == TOP_SIDE || pass.side == BOTTOM_SIDE {
        state.xx = math_abs(bullet.spx);
        state.yy = math_abs(bullet.spy);
    } else {
        state.xx = math_abs(bullet.spy);
        state.yy = math_abs(bullet.spx);
    }
    let grazes = state.yy < state.xx / GRAZE_RATIO
        || projectile(world, pass.index)?.current_frame == BOUNCING_FRAME;
    if grazes && pass.side != INSIDE {
        ricochet(state, world, events, pass)
    } else {
        go_through(state, world, events, pass)
    }
}

/// The bullet's speed into the wall turns back, then it bounces on with
/// part of its power from one unit off the hit point, or vanishes.
fn ricochet(state: &mut State, world: &mut World, events: &mut Events, pass: &Pass) -> Option<()> {
    let bullet = projectile_mut(world, pass.index)?;
    if pass.side == TOP_SIDE {
        bullet.spy = -math_abs(bullet.spy);
    }
    if pass.side == BOTTOM_SIDE {
        bullet.spy = math_abs(bullet.spy);
    }
    if pass.side == RIGHT_SIDE {
        bullet.spx = math_abs(bullet.spx);
    }
    if pass.side == LEFT_SIDE {
        bullet.spx = -math_abs(bullet.spx);
    }
    events.push(Event::Bullet(BulletEvent::ClearClipInterpolation(
        pass.index,
    )));
    if projectile(world, pass.index)?.current_frame == BOUNCING_FRAME {
        projectile_mut(world, pass.index)?.power *= BOUNCE_POWER_KEPT;
        if projectile(world, pass.index)?.power < MIN_POWER {
            projectile_mut(world, pass.index)?.visible = false;
        } else {
            let bullet = projectile(world, pass.index)?;
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::BounceBullet,
                bullet.position_horizontal,
                bullet.position_vertical,
            )?;
            step_off(state, world, pass)?;
        }
    } else {
        projectile_mut(world, pass.index)?.power *= RICOCHET_POWER_KEPT;
        if projectile(world, pass.index)?.power < MIN_POWER {
            projectile_mut(world, pass.index)?.visible = false;
        } else {
            step_off(state, world, pass)?;
        }
    }
    Some(())
}

/// `x`, `y` become the hit point moved one unit along each speed's sign,
/// and the clip turns along its speed (29416–29419, 29430–29433).
fn step_off(state: &mut State, world: &mut World, pass: &Pass) -> Option<()> {
    let speed_horizontal = projectile(world, pass.index)?.spx;
    projectile_mut(world, pass.index)?.position_horizontal =
        tracked(state, pass.rx.to_number() + math_sign(speed_horizontal))?;
    let speed_vertical = projectile(world, pass.index)?.spy;
    projectile_mut(world, pass.index)?.position_vertical =
        tracked(state, pass.ry.to_number() + math_sign(speed_vertical))?;
    let bullet = projectile_mut(world, pass.index)?;
    bullet.rotation = ROTATION_OFFSET - js_atan2(bullet.spx, bullet.spy) / PI * HALF_TURN_DEGREES;
    Some(())
}

/// The bullet's reach through the wall; with open space at its end, the
/// bullet goes back to its step's end `nx, ny`, throws debris where the
/// first probe of its reach (in steps of a tenth) leaves the boxes and
/// where it hit, and loses power; with no open space it vanishes.
fn go_through(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
) -> Option<()> {
    state.xx =
        projectile(world, pass.index)?.power * REACH_PER_POWER * state.weapon_penetration_factor;
    if state.xx > MAX_REACH * state.weapon_penetration_factor {
        state.xx = MAX_REACH * state.weapon_penetration_factor;
    }
    let bullet = projectile(world, pass.index)?;
    let reach_horizontal = pass.rx.to_number() + bullet.spx * state.xx;
    let reach_vertical = pass.ry.to_number() + bullet.spy * state.xx;
    if trace_point_no_ragdolls(state, reach_horizontal, reach_vertical)? {
        let end_horizontal = projectile(world, pass.index)?.nx;
        projectile_mut(world, pass.index)?.position_horizontal = tracked(state, end_horizontal)?;
        let end_vertical = projectile(world, pass.index)?.ny;
        projectile_mut(world, pass.index)?.position_vertical = tracked(state, end_vertical)?;
        let mut fraction = 1.0;
        let probe_step = PROBE_STEP;
        let mut probe = probe_step;
        while probe <= 1.0 {
            let bullet = projectile(world, pass.index)?;
            let probe_horizontal = pass.rx.to_number() + bullet.spx * state.xx * probe;
            let probe_vertical = pass.ry.to_number() + bullet.spy * state.xx * probe;
            if state.spatial.trace_point_only_boxes(
                probe_horizontal,
                probe_vertical,
                &mut state.tracep,
            )? {
                fraction = probe;
                break;
            }
            probe += probe_step;
        }
        throw_exit_debris(state, world, events, pass, fraction)?;
        throw_exit_debris(state, world, events, pass, fraction)?;
        throw_entry_debris(state, world, events, pass)?;
        throw_entry_debris(state, world, events, pass)?;
        projectile_mut(world, pass.index)?.power *= PENETRATION_POWER_KEPT;
        if projectile(world, pass.index)?.power < MIN_POWER {
            projectile_mut(world, pass.index)?.visible = false;
        }
    } else {
        projectile_mut(world, pass.index)?.visible = false;
    }
    Some(())
}

/// Metal debris flying on along the speed where the bullet leaves the
/// wall (29469, 29470).
fn throw_exit_debris(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
    fraction: f64,
) -> Option<()> {
    let bullet = projectile(world, pass.index)?;
    let (speed_horizontal, speed_vertical, power) = (bullet.spx, bullet.spy, bullet.power);
    effect(
        state,
        world,
        events,
        pass.rx.to_number() + speed_horizontal * state.xx * fraction,
        pass.ry.to_number() + speed_vertical * state.xx * fraction,
        METAL_KIND,
        speed_horizontal * power * DEBRIS_SPEED,
        speed_vertical * power * DEBRIS_SPEED,
    )
}

/// Metal debris flying back where the bullet hit (29475, 29476).
fn throw_entry_debris(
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
        pass.rx.to_number(),
        pass.ry.to_number(),
        METAL_KIND,
        -speed_horizontal * power * DEBRIS_SPEED,
        -speed_vertical * power * DEBRIS_SPEED,
    )
}
