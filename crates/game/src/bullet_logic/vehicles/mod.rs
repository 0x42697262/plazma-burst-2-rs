//! Projectiles hitting vehicles (frame2.js:29618–29887): each vehicle in
//! use that is not of the shooter's team, or a corvette of anyone else,
//! takes the hit by its kind: a car or walker at one of its parts, a gun
//! box inside its outline, a drone or corvette inside its box. Then the
//! driver is alerted and the local player's statistics, hit marker and
//! hit sounds follow.
use crate::atom::{Vehicle, World, slot};
use crate::bullet_logic::kinds::HAND_GRENADE;
use crate::bullet_logic::pass::Pass;
use crate::contact::{Events, State};
use crate::projectile::projectile;

pub(crate) mod hull;
pub(crate) mod report;
pub(crate) mod wheeled;

/// Vehicle kind `typ` of a car (`veh_jeep`).
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29625–29625
pub(crate) const CAR: f64 = 0.0;

/// Vehicle kind of a walker (`veh_walker`).
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29668–29668
pub(crate) const WALKER: f64 = 1.0;

/// Vehicle kind of a gun box (`veh_crate`).
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29710–29710
pub(crate) const GUN_BOX: f64 = 3.0;

/// Vehicle kind of a drone (`veh_drone`).
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29765–29827
pub(crate) const DRONE: f64 = 4.0;

/// Vehicle kind of a corvette (`veh_corvette`), which anyone but its
/// driver hits.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29622–29765
pub(crate) const CORVETTE: f64 = 7.0;

/// Health a vehicle loses per unit of the projectile's power, also the
/// damage the statistics and the hit marker count.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29657–29874
pub(crate) const DAMAGE_PER_POWER: f64 = 10.0;

/// Speeds of the three metal sparks of a hit, per unit of the
/// projectile's speed times its power, against its direction.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29662–29664
pub(crate) const SPARK_SPEEDS: [f64; 3] = [0.04, 0.05, 0.1];

/// The halving of the projectile's speed in the reach tests.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29643–29646
pub(crate) const HALF: f64 = 2.0;

/// The vehicle the global `i3` names. `None` where the original throws:
/// no vehicle there.
pub(crate) fn vehicle<'world>(state: &State, world: &'world World) -> Option<&'world Vehicle> {
    world.vehicles.get(slot(state.i3)?)
}

/// The vehicle the global `i3` names, to write.
pub(crate) fn vehicle_mut<'world>(
    state: &State,
    world: &'world mut World,
) -> Option<&'world mut Vehicle> {
    world.vehicles.get_mut(slot(state.i3)?)
}

/// Every vehicle in use faces the projectile, unless it is a hand
/// grenade; the loop variable is the global `i3`. `i2` is
/// `bullet_logic`'s local: the parts' loops leave the atom of the last
/// part tested in it, and a car or walker reads it before setting it
/// (frame2.js:29628: the first part is taken only when `i4` equals
/// `mp_myid`). `clock` is `getTimer()`, which `say` reads. `None` where
/// the original throws: a missing projectile, vehicle or character, a
/// failing effect, or a missing draw.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29618–29621
pub(crate) fn vehicle_hits(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
    i2: &mut f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if projectile(world, pass.index)?.cclass != HAND_GRENADE {
        state.i3 = 0.0;
        while state.i3 < state.vehiclestotal {
            if vehicle(state, world)?.io {
                hit_vehicle(state, world, events, pass.index, i2, clock)?;
            }
            state.i3 += 1.0;
        }
    }
    Some(())
}

/// One vehicle in use: a projectile without an owner, a vehicle without
/// a driver, a driver of another team, or a corvette of another player
/// meets the tests of its kind; `ok` tells whether one hit.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29622–29624
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29886–29887
fn hit_vehicle(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    i2: &mut f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if is_target(state, world, index)? {
        state.ok = false;
        if vehicle(state, world)?.typ == CAR {
            wheeled::hit_parts(state, world, events, index, i2, wheeled::Frame::Car)?;
        }
        if vehicle(state, world)?.typ == WALKER {
            wheeled::hit_parts(state, world, events, index, i2, wheeled::Frame::Walker)?;
        }
        if vehicle(state, world)?.typ == GUN_BOX {
            hull::hit_gun_box(state, world, events, index, i2)?;
        }
        let kind = vehicle(state, world)?.typ;
        if kind == DRONE || kind == CORVETTE {
            hull::hit_flier(state, world, events, index, i2, clock)?;
        }
        report::report_hit(state, world, events, index, clock)?;
    }
    Some(())
}

/// The condition at frame2.js:29622, tested left to right as `||` does.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn is_target(state: &State, world: &World, index: f64) -> Option<bool> {
    let owner = projectile(world, index)?.master;
    if owner == -1.0 {
        return Some(true);
    }
    let driven = vehicle(state, world)?;
    if driven.master == -1.0 {
        return Some(true);
    }
    let owner_team = world.mens.get(slot(owner)?)?.team;
    let driver_team = world.mens.get(slot(driven.master)?)?.team;
    if owner_team != driver_team {
        return Some(true);
    }
    Some(driven.typ == CORVETTE && owner != driven.master)
}
