//! A car or a walker: the projectile hits the first of its seven parts
//! whose box, the atom's radius widened by the projectile's step, holds
//! it.
use crate::atom::{World, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::barrel::number_at;
use crate::bullet_logic::vehicles::{DAMAGE_PER_POWER, HALF, SPARK_SPEEDS, vehicle, vehicle_mut};
use crate::contact::{Events, State};
use crate::effect::{METAL_EFFECT, SPARK_EFFECT, effect};
use crate::physics::math_abs;
use crate::projectile::{projectile, projectile_mut};

/// Number of parts the loop tests, the bound of `i4`.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29626, 29669
const PART_COUNT: f64 = 7.0;

/// Part number of `b_c` (car) or `b_p1` (walker).
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29632, 29675
const FIRST_BODY_PART: f64 = 2.0;

/// Part number of `b_c2` (car) or `b_p2` (walker).
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29634, 29677
const SECOND_BODY_PART: f64 = 3.0;

/// Part number of `b_c3` (car) or `b_p3` (walker).
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29636, 29679
const THIRD_BODY_PART: f64 = 4.0;

/// Part number of `b_w1b`.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29638, 29681
const FIRST_WHEEL_SECOND_PART: f64 = 5.0;

/// Part number of `b_w2b`.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29640, 29683
const SECOND_WHEEL_SECOND_PART: f64 = 6.0;

/// Share of a part's radius its box reaches.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29643–29689
const REACH_SHARE: f64 = 0.8;

/// Weight of the part's speed against the projectile's push, and the
/// divisor's base the projectile's power adds to.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29650–29694
const PUSH_WEIGHTS: (f64, f64) = (40.0, 39.0);

/// Which vehicle the parts belong to: the three body parts differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Frame {
    /// Kind 0: body parts `b_c`, `b_c2`, `b_c3`.
    Car,
    /// Kind 1: body parts `b_p1`, `b_p2`, `b_p3`.
    Walker,
}

/// The parts' loop over the global `i4` while no part was hit (`ok`):
/// `i2` takes the part's atom, `b_w1` only when `i4` equals `mp_myid`
/// (the original compares with `mp_myid`, not 0), else it keeps its
/// value. `None` where the original throws.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29625–29646
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29667–29689
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29709–29709
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn hit_parts(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    i2: &mut f64,
    frame: Frame,
) -> Option<()> {
    state.i4 = 0.0;
    while state.i4 < PART_COUNT && !state.ok {
        let driven = vehicle(state, world)?;
        if state.i4 == state.mp_myid {
            *i2 = driven.b_w1?;
        }
        if state.i4 == 1.0 {
            *i2 = driven.b_w2?;
        }
        if state.i4 == FIRST_BODY_PART {
            *i2 = match frame {
                Frame::Car => driven.b_c?,
                Frame::Walker => driven.b_p1?,
            };
        }
        if state.i4 == SECOND_BODY_PART {
            *i2 = match frame {
                Frame::Car => driven.b_c2?,
                Frame::Walker => driven.b_p2?,
            };
        }
        if state.i4 == THIRD_BODY_PART {
            *i2 = match frame {
                Frame::Car => driven.b_c3?,
                Frame::Walker => driven.b_p3?,
            };
        }
        if state.i4 == FIRST_WHEEL_SECOND_PART {
            *i2 = driven.b_w1b?;
        }
        if state.i4 == SECOND_WHEEL_SECOND_PART {
            *i2 = driven.b_w2b?;
        }
        let flown = projectile(world, index)?;
        let part = *i2;
        let atoms = &world.atoms;
        if flown.position_horizontal
            >= number_at(&atoms.ax, part)
                - number_at(&atoms.arad, part) * REACH_SHARE
                - math_abs(flown.spx) / HALF
                + flown.spx
        {
            if flown.position_horizontal
                <= number_at(&atoms.ax, part)
                    + number_at(&atoms.arad, part) * REACH_SHARE
                    + math_abs(flown.spx) / HALF
                    + flown.spx
            {
                if flown.position_vertical
                    >= number_at(&atoms.ay, part)
                        - number_at(&atoms.arad, part) * REACH_SHARE
                        - math_abs(flown.spy) / HALF
                        + flown.spy
                {
                    if flown.position_vertical
                        <= number_at(&atoms.ay, part)
                            + number_at(&atoms.arad, part) * REACH_SHARE
                            + math_abs(flown.spy) / HALF
                            + flown.spy
                    {
                        hit_part(state, world, events, index, part)?;
                    }
                }
            }
        }
        state.i4 += 1.0;
    }
    Some(())
}

/// The part's atom takes the push, wakes up, the vehicle loses health,
/// the projectile hides and sparks fly.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29647–29666
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29690–29708
fn hit_part(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    part: f64,
) -> Option<()> {
    let (kept_weight, divisor_base) = PUSH_WEIGHTS;
    state.ok = true;
    let flown = projectile(world, index)?;
    let (speed_horizontal, speed_vertical, power, knockback) = (
        flown.spx,
        flown.spy,
        flown.power,
        flown.knockback_multiplier,
    );
    let atom = slot(part)?;
    let pushed = world.atoms.atox.get_mut(atom)?;
    *pushed =
        (*pushed * kept_weight + speed_horizontal * power * knockback) / (divisor_base + power);
    let pushed = world.atoms.atoy.get_mut(atom)?;
    *pushed = (*pushed * kept_weight + speed_vertical * power * knockback) / (divisor_base + power);
    wake_up_atom(world, part, SleepTimer::Reset)?;
    let power = projectile(world, index)?.power;
    vehicle_mut(state, world)?.hea -= power * DAMAGE_PER_POWER;
    projectile_mut(world, index)?.visible = false;
    spray_sparks(state, world, events, index)
}

/// `effect` kind 1 with the projectile's power, then three metal sparks
/// against its direction, at its position (frame2.js:29660–29664,
/// 29702–29706, 29821–29825). `None` where an effect fails or the
/// projectile is missing.
pub(crate) fn spray_sparks(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let flown = projectile(world, index)?;
    let (horizontal, vertical, power) = (
        flown.position_horizontal,
        flown.position_vertical,
        flown.power,
    );
    effect(
        state,
        world,
        events,
        horizontal,
        vertical,
        SPARK_EFFECT,
        power,
        0.0,
    )?;
    for share in SPARK_SPEEDS {
        let flown = projectile(world, index)?;
        let (horizontal, vertical, first, second) = (
            flown.position_horizontal,
            flown.position_vertical,
            -flown.spx * flown.power * share,
            -flown.spy * flown.power * share,
        );
        effect(
            state,
            world,
            events,
            horizontal,
            vertical,
            METAL_EFFECT,
            first,
            second,
        )?;
    }
    Some(())
}
