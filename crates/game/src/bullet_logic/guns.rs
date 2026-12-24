//! Projectiles hitting guns lying on the ground: a gun nobody holds,
//! near the projectile, whose front or rear atom it crossed or whose
//! barrel line its step crossed, is pushed at both ends by the share of
//! the other end's distance, and the projectile passes on, ignoring it.
use crate::atom::{World, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::barrel::number_at;
use crate::bullet_logic::atom_cross::bullet_hits_atom;
use crate::bullet_logic::ignore::{GUN_KIND, ignore_target, is_ignored};
use crate::bullet_logic::kinds::HAND_GRENADE;
use crate::bullet_logic::pass::Pass;
use crate::contact::{Events, Sound, State, Subject};
use crate::effect::{METAL_EFFECT, SPARK_EFFECT, effect};
use crate::physics::dist2_d;
use crate::projectile::projectile;
use crate::trace::check_cross;

/// Half the side of the box around the gun the projectile must be in.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29900–29903
const GUN_REACH: f64 = 100.0;

/// Push of a gun's atom per unit of the projectile's speed times its
/// power and the other end's share of the distance.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29927–29930
const GUN_PUSH: f64 = 0.1;

/// Speed of the metal spark per unit of the projectile's speed times its
/// power, against its direction.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29943–29943
const SPARK_SPEED: f64 = 0.04;

/// Every gun not ignored by the projectile, unless it is a hand grenade;
/// the loop variable is `bullet_logic`'s local `i2`, the gun tested goes
/// to the global `mc2`. `None` where the original throws: a missing
/// projectile or gun, a NaN position, or a failing effect.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29889–29899
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29952–29952
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn gun_hits(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
    i2: &mut f64,
) -> Option<()> {
    let index = pass.index;
    if projectile(world, index)?.cclass != HAND_GRENADE {
        *i2 = 0.0;
        while *i2 < state.gunstotal {
            if !is_ignored(state, world, index, GUN_KIND, *i2)? {
                let gun = slot(*i2)?;
                if world.guns.get(gun)?.io {
                    if world.guns.get(gun)?.picken_by != projectile(world, index)?.master {
                        if world.guns.get(gun)?.picken_by == -1.0 {
                            state.mc2 = Some(Subject::Gun(gun));
                            hit_gun(state, world, events, index, gun, *i2)?;
                        }
                    }
                }
            }
            *i2 += 1.0;
        }
    }
    Some(())
}

/// The gun in `mc2`, slot `gun` numbered `number`: the box test, then
/// the crossing tests in order until one holds.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29900–29910
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29951–29951
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn hit_gun(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    gun: usize,
    number: f64,
) -> Option<()> {
    let flown = projectile(world, index)?;
    let lying = world.guns.get(gun)?;
    if flown.position_horizontal >= lying.position_horizontal - GUN_REACH {
        if flown.position_horizontal <= lying.position_horizontal + GUN_REACH {
            if flown.position_vertical >= lying.position_vertical - GUN_REACH {
                if flown.position_vertical <= lying.position_vertical + GUN_REACH {
                    let front = world.guns.get(gun)?.b_p1;
                    let mut is_hit = bullet_hits_atom(state, world, index, front)?;
                    if !is_hit {
                        let rear = world.guns.get(gun)?.b_p2;
                        is_hit = bullet_hits_atom(state, world, index, rear)?;
                    }
                    if !is_hit {
                        let flown = projectile(world, index)?;
                        let lying = world.guns.get(gun)?;
                        let atoms = &world.atoms;
                        is_hit = check_cross(
                            state,
                            flown.flight.lx.to_number(),
                            flown.flight.ly.to_number(),
                            flown.nx,
                            flown.ny,
                            number_at(&atoms.ax, lying.b_p1),
                            number_at(&atoms.ay, lying.b_p1),
                            number_at(&atoms.ax, lying.b_p2),
                            number_at(&atoms.ay, lying.b_p2),
                            index,
                        );
                    }
                    if is_hit {
                        push_gun(state, world, events, index, gun, number)?;
                    }
                }
            }
        }
    }
    Some(())
}

/// The projectile ignores the gun from now on and sounds; each end of
/// the gun (the globals `xx` and `xx2` hold the projectile's distance to
/// the front and the rear, as shares of their sum `u` when it is above
/// 1) takes the push by the other end's share and wakes; sparks fly.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29911–29950
fn push_gun(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    gun: usize,
    number: f64,
) -> Option<()> {
    ignore_target(state, world, index, GUN_KIND, number)?;
    let flown = projectile(world, index)?;
    let (horizontal, vertical) = (flown.position_horizontal, flown.position_vertical);
    if flown.power < 1.0 {
        crate::positioned_sound::play_sound(state, events, Sound::Wea1, horizontal, vertical)?;
    } else {
        crate::positioned_sound::play_sound(state, events, Sound::Wea2, horizontal, vertical)?;
    }
    let (front, rear) = {
        let lying = world.guns.get(gun)?;
        (lying.b_p1, lying.b_p2)
    };
    let atoms = &world.atoms;
    state.xx = dist2_d(
        horizontal,
        vertical,
        number_at(&atoms.ax, front),
        number_at(&atoms.ay, front),
    );
    state.xx2 = dist2_d(
        horizontal,
        vertical,
        number_at(&atoms.ax, rear),
        number_at(&atoms.ay, rear),
    );
    state.horizontal_contact = state.xx + state.xx2;
    if state.horizontal_contact > 1.0 {
        state.xx /= state.horizontal_contact;
        state.xx2 /= state.horizontal_contact;
    }
    let flown = projectile(world, index)?;
    let (speed_horizontal, speed_vertical, power, knockback) = (
        flown.spx,
        flown.spy,
        flown.power,
        flown.knockback_multiplier,
    );
    let front_slot = slot(front)?;
    *world.atoms.atox.get_mut(front_slot)? +=
        speed_horizontal * power * GUN_PUSH * state.xx2 * knockback;
    *world.atoms.atoy.get_mut(front_slot)? +=
        speed_vertical * power * GUN_PUSH * state.xx2 * knockback;
    let rear_slot = slot(rear)?;
    *world.atoms.atox.get_mut(rear_slot)? +=
        speed_horizontal * power * GUN_PUSH * state.xx * knockback;
    *world.atoms.atoy.get_mut(rear_slot)? +=
        speed_vertical * power * GUN_PUSH * state.xx * knockback;
    wake_up_atom(world, front, SleepTimer::Reset)?;
    wake_up_atom(world, rear, SleepTimer::Reset)?;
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
    let flown = projectile(world, index)?;
    let (horizontal, vertical, first, second) = (
        flown.position_horizontal,
        flown.position_vertical,
        -flown.spx * flown.power * SPARK_SPEED,
        -flown.spy * flown.power * SPARK_SPEED,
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
    )
}
