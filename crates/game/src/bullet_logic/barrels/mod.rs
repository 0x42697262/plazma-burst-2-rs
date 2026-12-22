//! A projectile against the barrels (frame2.js:30002–30233): an intact
//! barrel it crosses takes damage and pushes its four atoms; a half of a
//! broken barrel it crosses ([`broken`]) only pushes its atoms. A hand
//! grenade passes every barrel.
use crate::atom::{Barrel, World, slot};
use crate::barrel::{BarrelBlow, BarrelSync, hurt_barrel};
use crate::bullet_logic::atom_cross::crosses_polygon;
use crate::bullet_logic::ignore::{BARREL_KIND, ignore_target, is_ignored};
use crate::bullet_logic::kinds::HAND_GRENADE;
use crate::bullet_logic::pass::Pass;
use crate::contact::{Events, State, Subject, js_max};
use crate::effect::{METAL_EFFECT, SPARK_EFFECT, effect};
use crate::physics::math_abs;
use crate::projectile::{projectile, projectile_mut};
use crate::script_value::{ScriptValue, write};

pub(crate) mod broken;

/// Margin around an intact barrel's position, widened by the step's
/// length on each axis, inside which the projectile's end is tested.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30016–30019
const BOX_MARGIN: f64 = 30.0;

/// The morph of the barrel's four atoms the crossing test reads.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30072–30072
const POLYGON_MORPH: f64 = -0.75;

/// Weight of an atom's own speed against the projectile's push.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30081–30199
pub(crate) const SPEED_WEIGHT: f64 = 7.0;

/// Health an intact barrel loses per unit of the projectile's power.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30093–30093
const DAMAGE_PER_POWER: f64 = 20.0;

/// Factors of the projectile's speed and power of the three metal
/// sparks thrown back from the hit point.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30109–30225
pub(crate) const SPARK_SPEEDS: (f64, f64, f64) = (0.04, 0.05, 0.1);

/// Power a projectile loses in a barrel that survives the hit.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30118–30118
const POWER_LOSS: f64 = 1.5;

/// Power under which the projectile is hidden after a hit.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30135–30220
pub(crate) const HIDDEN_POWER: f64 = 0.4;

/// The barrel the global `mc2` holds. Only this block's writes of `mc2`
/// reach these reads, so it is always a barrel; `None` otherwise.
pub(crate) fn held_barrel<'world>(state: &State, world: &'world World) -> Option<&'world Barrel> {
    match state.mc2? {
        Subject::Barrel(index) => world.barrels.get(index),
        Subject::Character(_) | Subject::Gun(_) | Subject::Vehicle(_) => None,
    }
}

/// [`held_barrel`] to write.
fn held_barrel_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Barrel> {
    match state.mc2? {
        Subject::Barrel(index) => world.barrels.get_mut(index),
        Subject::Character(_) | Subject::Gun(_) | Subject::Vehicle(_) => None,
    }
}

/// `atox[atom]=(atox[atom]*7+spx*power*knockback)/(7+power)` and the
/// same for `atoy`: projectile `bullet` pushes the atom. `None` where the
/// projectile is missing or the atom names no element (where the
/// original would write a property of that name).
pub(crate) fn push_atom(world: &mut World, bullet: f64, atom: f64) -> Option<()> {
    let index = slot(atom)?;
    let current = projectile(world, bullet)?;
    let (speed, power, knockback) = (current.spx, current.power, current.knockback_multiplier);
    let horizontal = world.atoms.atox.get_mut(index)?;
    *horizontal = (*horizontal * SPEED_WEIGHT + speed * power * knockback) / (SPEED_WEIGHT + power);
    let current = projectile(world, bullet)?;
    let (speed, power, knockback) = (current.spy, current.power, current.knockback_multiplier);
    let vertical = world.atoms.atoy.get_mut(index)?;
    *vertical = (*vertical * SPEED_WEIGHT + speed * power * knockback) / (SPEED_WEIGHT + power);
    Some(())
}

/// `aio[atom]=true`: the atom wakes.
pub(crate) fn wake(world: &mut World, atom: f64) -> Option<()> {
    write(&mut world.atoms.aio, atom, ScriptValue::Boolean(true))
}

/// The three metal sparks thrown back against projectile `bullet`'s
/// speed from a hit point.
pub(crate) fn throw_sparks(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    bullet: f64,
    point: (f64, f64),
) -> Option<()> {
    let (horizontal, vertical) = point;
    let (first, second, third) = SPARK_SPEEDS;
    for factor in [first, second, third] {
        let current = projectile(world, bullet)?;
        let speed_horizontal = -current.spx * current.power * factor;
        let speed_vertical = -current.spy * current.power * factor;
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
    }
    Some(())
}

/// Projectile `pass.index` against each barrel it does not ignore, held
/// in the global `mc2`. The loop variable is `bullet_logic`'s local `i2`.
/// `clock` is `getTimer()`, read once for each barrel hurt. `None` where
/// the original throws or a callee reaches code not translated.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30002–30009
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30139–30142
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30232–30233
pub(crate) fn hit_barrels(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let bullet = pass.index;
    if projectile(world, bullet)?.cclass != HAND_GRENADE {
        let mut barrel = 0.0;
        while barrel < state.barrelstotal {
            if !is_ignored(state, world, bullet, BARREL_KIND, barrel)? {
                if world.barrels.get(slot(barrel)?)?.hea > 0.0 {
                    state.mc2 = Some(Subject::Barrel(slot(barrel)?));
                    hit_intact_barrel(state, world, events, bullet, barrel, clock)?;
                } else {
                    state.mc2 = Some(Subject::Barrel(slot(barrel)?));
                    broken::hit_broken_barrel(state, world, events, bullet, barrel)?;
                }
            }
            barrel += 1.0;
        }
    }
    Some(())
}

/// The intact barrel `mc2`: when the projectile's end is near it, the
/// shooter is this player, a bot, or the game is offline, and the step
/// crosses its four atoms, the projectile passes it from now on, pushes
/// its atoms, hurts it and throws sparks; it loses power in a barrel that
/// survives, counted for the local player, and hides when it is spent.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30010–30072
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30138–30138
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn hit_intact_barrel(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    bullet: f64,
    barrel: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let current = projectile(world, bullet)?;
    let held = held_barrel(state, world)?;
    let (next_horizontal, next_vertical) = (current.nx, current.ny);
    let last_horizontal = current.flight.lx.to_number();
    let last_vertical = current.flight.ly.to_number();
    if next_horizontal
        > held.position_horizontal - BOX_MARGIN - math_abs(last_horizontal - next_horizontal)
    {
        if next_horizontal
            < held.position_horizontal + BOX_MARGIN + math_abs(last_horizontal - next_horizontal)
        {
            if next_vertical
                > held.position_vertical - BOX_MARGIN - math_abs(last_vertical - next_vertical)
            {
                if next_vertical
                    < held.position_vertical + BOX_MARGIN + math_abs(last_vertical - next_vertical)
                {
                    let may_hit = current.master == state.mp_myid
                        || !world.mens.get(slot(current.master)?)?.isplayer
                        || !state.mp_mode;
                    if may_hit {
                        let atoms = [
                            held.b_left_top,
                            held.b_right_top,
                            held.b_right_bottom,
                            held.b_left_bottom,
                        ];
                        let center = (held.position_horizontal, held.position_vertical);
                        if crosses_polygon(state, world, bullet, &atoms, POLYGON_MORPH, center)? {
                            hurt_crossed_barrel(state, world, events, bullet, barrel, clock)?;
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// The step crossed the intact barrel `mc2` at `retux`, `retuy`.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30073–30137
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn hurt_crossed_barrel(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    bullet: f64,
    barrel: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let point = (state.retux, state.retuy);
    ignore_target(state, world, bullet, BARREL_KIND, barrel)?;
    let held = held_barrel(state, world)?;
    let corners = [
        held.b_left_top,
        held.b_right_top,
        held.b_right_bottom,
        held.b_left_bottom,
    ];
    for atom in corners {
        push_atom(world, bullet, atom)?;
    }
    let current = projectile(world, bullet)?;
    let (power, master) = (current.power, current.master);
    held_barrel_mut(state, world)?.hea -= power * DAMAGE_PER_POWER;
    held_barrel_mut(state, world)?.master = master;
    let date_now = clock();
    hurt_barrel(
        state,
        world,
        events,
        barrel,
        BarrelSync::Send,
        BarrelBlow::Explosion,
        date_now,
    )?;
    let held = held_barrel(state, world)?;
    let corners = [
        held.b_left_top,
        held.b_right_top,
        held.b_right_bottom,
        held.b_left_bottom,
    ];
    for atom in corners {
        wake(world, atom)?;
    }
    let (horizontal, vertical) = point;
    let power = projectile(world, bullet)?.power;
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
    throw_sparks(state, world, events, bullet, point)?;
    if held_barrel(state, world)?.hea > 0.0 {
        let current = projectile_mut(world, bullet)?;
        current.power = js_max(0.0, current.power - POWER_LOSS);
        if current.master == state.mp_myid {
            state.fun_nice_bullets += 1.0;
        }
    }
    if projectile(world, bullet)?.power < HIDDEN_POWER {
        projectile_mut(world, bullet)?.visible = false;
    }
    Some(())
}
