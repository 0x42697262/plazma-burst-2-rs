//! After a vehicle hit: its driver is alerted and hunts the shooter; a
//! hit of the local player counts in its statistics, shows the hit
//! marker, feeds the hit sound and reports the frag, and a sword-reflected
//! bullet that destroys an enemy's vehicle earns badge 17.
use crate::alert::alerted;
use crate::atom::{World, slot};
use crate::bullet_logic::vehicles::{DAMAGE_PER_POWER, vehicle};
use crate::contact::{Event, Events, State};
use crate::death::SWORDS;
use crate::hit_sound::{damage_report, queue_frag};
use crate::projectile::projectile;

/// Opacity the hit marker gains more when the vehicle is destroyed.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29870–29870
const DESTROYED_MARKER: f64 = 0.5;

/// Badge for destroying an enemy's vehicle with a bullet reflected by
/// swords.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29884–29884
const REFLECTED_VEHICLE_BADGE: f64 = 17.0;

/// When a part was hit (`ok`) and the vehicle has a driver and is not
/// destroyed. The hit marker `$eMpсp` is the white flash
/// [`State::whitness_alpha`], which the frame's tail fades. `None` where
/// the original throws: a missing projectile, vehicle or character, or a
/// missing draw.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29847–29863
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29878–29885
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn report_hit(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.ok {
        if vehicle(state, world)?.master != -1.0 {
            if !vehicle(state, world)?.dead {
                let driver = slot(vehicle(state, world)?.master)?;
                alerted(state, world, events, driver)?;
                let owner = projectile(world, index)?.master;
                let driver = slot(vehicle(state, world)?.master)?;
                world.mens.get_mut(driver)?.hunt = owner;
                if projectile(world, index)?.master == state.mp_myid {
                    if !vehicle(state, world)?.dead {
                        state.fun_nice_bullets += 1.0;
                        state.fun_damage_made += projectile(world, index)?.power * DAMAGE_PER_POWER;
                    }
                }
                if projectile(world, index)?.master == state.mp_myid {
                    report_own_hit(state, world, events, index)?;
                }
                let driver_team = world.mens.get(slot(vehicle(state, world)?.master)?)?.team;
                let own_team = world.mens.get(slot(state.mp_myid)?)?.team;
                if driver_team != own_team {
                    if !vehicle(state, world)?.dead {
                        if vehicle(state, world)?.hea <= 0.0 {
                            if projectile(world, index)?.thisis == SWORDS {
                                crate::trigger::shared_clock(clock, |now| {
                                    crate::badge::inc_badge(
                                        state,
                                        events,
                                        now,
                                        REFLECTED_VEHICLE_BADGE,
                                    )
                                })?;
                            }
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// The local player's hit: the hit marker with high quality and screen
/// effects, `damage_report`, and `frag_report` when the vehicle is
/// destroyed, whose second argument is the driver's character.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29864–29877
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn report_own_hit(state: &mut State, world: &World, events: &mut Events, index: f64) -> Option<()> {
    let power = projectile(world, index)?.power;
    if state.hq && state.screen_effects {
        state.whitness_alpha += power * DAMAGE_PER_POWER / vehicle(state, world)?.hmax;
        if vehicle(state, world)?.hea <= 0.0 {
            state.whitness_alpha += DESTROYED_MARKER;
        }
        state.whitness_visible = true;
    }
    events.push(Event::DamageReport(power * DAMAGE_PER_POWER));
    damage_report(state, power * DAMAGE_PER_POWER);
    if vehicle(state, world)?.hea <= 0.0 {
        let driver = vehicle(state, world)?.master;
        let same_team =
            world.mens.get(slot(driver)?)?.team == world.mens.get(slot(state.mp_myid)?)?.team;
        events.push(Event::FragReport(same_team, driver));
        queue_frag(state, driver);
    }
    Some(())
}
