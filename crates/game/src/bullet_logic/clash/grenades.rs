//! A bullet, rocket, rail, reflector or plasma ball hitting a launched or
//! hand grenade: the grenade's atom is pushed and the projectile loses
//! power.
use crate::atom::{World, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::barrel::number_at;
use crate::bullet_logic::clash::is_present;
use crate::bullet_logic::events::BulletEvent;
use crate::bullet_logic::ignore::{BULLET_KIND, ignore_target, is_ignored};
use crate::bullet_logic::kinds::{HAND_GRENADE, LAUNCHED_GRENADE};
use crate::bullet_logic::pass::Pass;
use crate::contact::{Event, Events, State, js_max};
use crate::effect::{METAL_EFFECT, SPARK_EFFECT, effect};
use crate::physics::math_abs;
use crate::projectile::{projectile, projectile_mut};
use crate::script_value::ScriptValue;
use crate::trace::check_cross;

/// Lowest `netcode` at which the server synchronizes projectiles.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28560–28597
const SYNCED_NETCODE: f64 = 3.0;

/// Half the side of the box around a grenade's atom a projectile hits.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28570–28585
const GRENADE_HALF_SIDE: f64 = 5.0;

/// Factor of the push `RELIABLE_HIT_GRENADE` sends: `$ММ.$MеМMА`.
///
/// Original: `$ММ.$MеМMА`, game/scripts/libs/flash.js:178–178
const NETWORK_SPEED_SCALE: f64 = 5.0;

/// Speed of the metal effect of a grenade hit per unit of speed and
/// power.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28614–28614
const GRENADE_SPARK_SPEED: f64 = 0.04;

/// Power a projectile loses on a grenade.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28617–28617
const GRENADE_LOSS: f64 = 0.5;

/// Power below which a projectile is spent after a grenade.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28619–28619
const GRENADE_SPENT_POWER: f64 = 0.4;

/// Each visible grenade, other than the projectile itself, that the
/// projectile does not ignore and whose atom's box it crosses this step
/// is hit once: the projectile then ignores it. Only a projectile that
/// is not a grenade, and in multiplayer only one this machine decides:
/// a bot's, below netcode 3 or the local player's. `None` where the
/// original throws or an effect does.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:28559–28625
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn hit_grenades(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
) -> Option<()> {
    let index = pass.index;
    let cclass = projectile(world, index)?.cclass;
    if cclass != HAND_GRENADE && cclass != LAUNCHED_GRENADE {
        if is_decided_here(state, world, index)? {
            let mut other = 0.0;
            while other <= state.pulsmax {
                if index != other {
                    if is_present(world, other) {
                        let other_class = projectile(world, other)?.cclass;
                        if other_class == HAND_GRENADE || other_class == LAUNCHED_GRENADE {
                            if !is_ignored(state, world, index, BULLET_KIND, other)? {
                                hit_grenade(state, world, events, index, other)?;
                            }
                        }
                    }
                }
                other += 1.0;
            }
        }
    }
    Some(())
}

/// `!mp_mode||!mens[master].isplayer||netcode<3||master===mp_myid`
/// (frame2.js:28560). `None` where the original throws on a missing
/// character.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn is_decided_here(state: &State, world: &World, index: f64) -> Option<bool> {
    if !state.mp_mode {
        return Some(true);
    }
    let master = projectile(world, index)?.master;
    if !world.mens.get(slot(master)?)?.isplayer {
        return Some(true);
    }
    Some(state.netcode < SYNCED_NETCODE || master == state.mp_myid)
}

/// Projectile `index` against grenade `other`, whose atom goes to `i3`
/// (frame2.js:28568–28624).
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn hit_grenade(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    other: f64,
) -> Option<()> {
    state.i3 = projectile(world, other)?.attached;
    let bullet = projectile(world, index)?;
    let atom_horizontal = number_at(&world.atoms.ax, state.i3);
    let atom_vertical = number_at(&world.atoms.ay, state.i3);
    let last_horizontal = bullet.flight.lx.to_number();
    let last_vertical = bullet.flight.ly.to_number();
    let reach_horizontal = math_abs(last_horizontal - bullet.nx);
    let reach_vertical = math_abs(last_vertical - bullet.ny);
    if bullet.nx > atom_horizontal - GRENADE_HALF_SIDE - reach_horizontal {
        if bullet.nx < atom_horizontal + GRENADE_HALF_SIDE + reach_horizontal {
            if bullet.ny > atom_vertical - GRENADE_HALF_SIDE - reach_vertical {
                if bullet.ny < atom_vertical + GRENADE_HALF_SIDE + reach_vertical {
                    let step = (last_horizontal, last_vertical, bullet.nx, bullet.ny);
                    if crosses_box(state, step, (atom_horizontal, atom_vertical), index) {
                        push_grenade(state, world, events, index, other)?;
                    }
                }
            }
        }
    }
    Some(())
}

/// `check_cross` of the step with either diagonal of the box around
/// the atom (frame2.js:28575–28585).
fn crosses_box(
    state: &mut State,
    step: (f64, f64, f64, f64),
    atom: (f64, f64),
    index: f64,
) -> bool {
    let (last_horizontal, last_vertical, next_horizontal, next_vertical) = step;
    let (horizontal, vertical) = atom;
    check_cross(
        state,
        last_horizontal,
        last_vertical,
        next_horizontal,
        next_vertical,
        horizontal - GRENADE_HALF_SIDE,
        vertical - GRENADE_HALF_SIDE,
        horizontal + GRENADE_HALF_SIDE,
        vertical + GRENADE_HALF_SIDE,
        index,
    ) || check_cross(
        state,
        last_horizontal,
        last_vertical,
        next_horizontal,
        next_vertical,
        horizontal + GRENADE_HALF_SIDE,
        vertical - GRENADE_HALF_SIDE,
        horizontal - GRENADE_HALF_SIDE,
        vertical + GRENADE_HALF_SIDE,
        index,
    )
}

/// The hit itself: the projectile ignores the grenade, pushes its atom
/// `i3`, tells the server, wakes the atom, makes a spark and a metal
/// effect and loses power (frame2.js:28588–28623).
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn push_grenade(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    other: f64,
) -> Option<()> {
    ignore_target(state, world, index, BULLET_KIND, other)?;
    let bullet = projectile(world, index)?;
    let push_horizontal = bullet.spx * bullet.power / number_at(&world.atoms.arad, state.i3)
        * bullet.knockback_multiplier;
    let push_vertical = bullet.spy * bullet.power / number_at(&world.atoms.arad, state.i3)
        * bullet.knockback_multiplier;
    *world.atoms.atox.get_mut(slot(state.i3)?)? += push_horizontal;
    *world.atoms.atoy.get_mut(slot(state.i3)?)? += push_vertical;
    if state.mp_mode && !state.mp_spectator && state.netcode >= SYNCED_NETCODE {
        let grenade = projectile(world, other)?;
        if !grenade.network_id.strictly_equals(ScriptValue::Undefined)
            && grenade.master != state.mp_myid
        {
            let bullet = projectile(world, index)?;
            if !bullet.network_id.strictly_equals(ScriptValue::Undefined)
                && bullet.master == state.mp_myid
            {
                events.push(Event::Bullet(BulletEvent::SendHitGrenade(
                    grenade.network_id,
                    bullet.network_id,
                    push_horizontal * NETWORK_SPEED_SCALE,
                    push_vertical * NETWORK_SPEED_SCALE,
                )));
            }
        }
    }
    wake_up_atom(world, state.i3, SleepTimer::Reset)?;
    let bullet = projectile(world, index)?;
    let (horizontal, vertical, power) = (
        bullet.position_horizontal,
        bullet.position_vertical,
        bullet.power,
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
    let bullet = projectile(world, index)?;
    let (horizontal, vertical) = (bullet.position_horizontal, bullet.position_vertical);
    let speed_horizontal = -bullet.spx * bullet.power * GRENADE_SPARK_SPEED;
    let speed_vertical = -bullet.spy * bullet.power * GRENADE_SPARK_SPEED;
    effect(
        state,
        world,
        events,
        horizontal,
        vertical,
        METAL_EFFECT,
        speed_horizontal,
        speed_vertical,
    )?;
    let bullet = projectile_mut(world, index)?;
    bullet.power = js_max(0.0, bullet.power - GRENADE_LOSS);
    if bullet.power < GRENADE_SPENT_POWER {
        bullet.visible = false;
    }
    Some(())
}
