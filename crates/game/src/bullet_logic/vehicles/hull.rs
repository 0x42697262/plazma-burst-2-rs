//! A gun box, hit inside its outline, and a drone or corvette, hit
//! inside the box around its center atom.
use crate::atom::{ElementKey, World, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::barrel::number_at;
use crate::bullet_logic::atom_cross::crosses_polygon;
use crate::bullet_logic::atoms::reset_sleep_time;
use crate::bullet_logic::events::BulletEvent;
use crate::bullet_logic::vehicles::wheeled::spray_sparks;
use crate::bullet_logic::vehicles::{
    DAMAGE_PER_POWER, DRONE, HALF, SPARK_SPEEDS, vehicle, vehicle_mut,
};
use crate::contact::{Event, Events, Sound, State};
use crate::effect::{METAL_EFFECT, SPARK_EFFECT, effect};
use crate::physics::math_abs;
use crate::projectile::{projectile, projectile_mut};
use crate::script_value::{ScriptValue, write};

/// Reach of the gun box's center atom box around the projectile's end.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29714–29717
const BOX_REACH: f64 = 30.0;

/// Share by which the box's outline grows away from its center for the
/// crossing test.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29718–29718
const BOX_OUTLINE_MORPH: f64 = -0.5;

/// Push of each box atom per unit of the projectile's speed times its
/// power.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29725–29738
const BOX_PUSH: f64 = 0.03;

/// Half width and half height of a drone's box.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29771–29772
const DRONE_REACH: (f64, f64) = (20.0, 20.0);

/// Half width and half height of a corvette's box.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29776–29777
const CORVETTE_REACH: (f64, f64) = (75.0, 50.0);

/// Push of a drone's atoms per unit of the projectile's speed times its
/// power.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29788–29789
const DRONE_PUSH: f64 = 0.05;

/// Push of a corvette's atoms per unit of the projectile's speed times
/// its power.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29793–29794
const CORVETTE_PUSH: f64 = 0.01;

/// A draw above this plays the first capsule hit sound.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29834–29834
const SOUND_CHOICE: f64 = 0.5;

/// A living gun box: when the projectile's end lies near its center atom
/// `b_c` (into `i2`) and its step crosses the box's widened outline, the
/// crossing point (`retux`, `retuy`) is where the sparks fly. `None`
/// where the original throws.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29710–29724
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29763–29764
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn hit_gun_box(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    i2: &mut f64,
) -> Option<()> {
    if vehicle(state, world)?.hea > 0.0 {
        *i2 = vehicle(state, world)?.b_c?;
        let center = *i2;
        let flown = projectile(world, index)?;
        let atoms = &world.atoms;
        if flown.nx >= number_at(&atoms.ax, center) - BOX_REACH - math_abs(flown.spx) {
            if flown.nx <= number_at(&atoms.ax, center) + BOX_REACH + math_abs(flown.spx) {
                if flown.ny >= number_at(&atoms.ay, center) - BOX_REACH - math_abs(flown.spy) {
                    if flown.ny <= number_at(&atoms.ay, center) + BOX_REACH + math_abs(flown.spy) {
                        let driven = vehicle(state, world)?;
                        let [left_top, right_top, left_bottom, right_bottom] = driven.corners;
                        let outline = [left_top, right_top, right_bottom, left_bottom];
                        let middle = (driven.position_horizontal, driven.position_vertical);
                        if crosses_polygon(
                            state,
                            world,
                            index,
                            &outline,
                            BOX_OUTLINE_MORPH,
                            middle,
                        )? {
                            let hit = (state.retux, state.retuy);
                            state.ok = true;
                            push_gun_box(state, world, events, index, center, hit)?;
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// The box's center and corner atoms take the push and wake, the box
/// loses health, the projectile hides, sparks fly at the crossing point
/// `hit` and the box sounds. The corners are `undefined` only once a
/// dead box disposed them, which its positive health rules out here;
/// `None` there, and where the original throws.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29725–29762
fn push_gun_box(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    center: f64,
    hit: (f64, f64),
) -> Option<()> {
    let push = |world: &World| -> Option<(f64, f64)> {
        let flown = projectile(world, index)?;
        Some((
            flown.spx * flown.power * BOX_PUSH * flown.knockback_multiplier,
            flown.spy * flown.power * BOX_PUSH * flown.knockback_multiplier,
        ))
    };
    let (horizontal, vertical) = push(world)?;
    add_speed(world, center, horizontal, vertical)?;
    let [left_top, right_top, left_bottom, right_bottom] = vehicle(state, world)?.corners;
    let (left_top, right_top) = (left_top?, right_top?);
    let (left_bottom, right_bottom) = (left_bottom?, right_bottom?);
    for corner in [left_top, right_top, left_bottom, right_bottom] {
        let (horizontal, vertical) = push(world)?;
        add_speed(world, corner, horizontal, vertical)?;
    }
    wake_up_atom(world, center, SleepTimer::Reset)?;
    for corner in [left_top, right_top, left_bottom, right_bottom] {
        write(&mut world.atoms.aio, corner, ScriptValue::Boolean(true))?;
    }
    let power = projectile(world, index)?.power;
    vehicle_mut(state, world)?.hea -= power * DAMAGE_PER_POWER;
    for corner in [left_top, right_top, left_bottom, right_bottom] {
        reset_sleep_time(world, corner)?;
    }
    projectile_mut(world, index)?.visible = false;
    let (hit_horizontal, hit_vertical) = hit;
    effect(
        state,
        world,
        events,
        hit_horizontal,
        hit_vertical,
        SPARK_EFFECT,
        power,
        0.0,
    )?;
    for share in SPARK_SPEEDS {
        let flown = projectile(world, index)?;
        let (first, second) = (
            -flown.spx * flown.power * share,
            -flown.spy * flown.power * share,
        );
        effect(
            state,
            world,
            events,
            hit_horizontal,
            hit_vertical,
            METAL_EFFECT,
            first,
            second,
        )?;
    }
    let flown = projectile(world, index)?;
    crate::positioned_sound::play_sound(
        state,
        events,
        Sound::BoxVer3,
        flown.position_horizontal,
        flown.position_vertical,
    )?;
    Some(())
}

/// `atox[atom]+=horizontal; atoy[atom]+=vertical`. `None` where the atom
/// is missing.
fn add_speed(
    world: &mut World,
    atom: impl ElementKey,
    horizontal: f64,
    vertical: f64,
) -> Option<()> {
    let atom = slot(atom)?;
    *world.atoms.atox.get_mut(atom)? += horizontal;
    *world.atoms.atoy.get_mut(atom)? += vertical;
    Some(())
}

/// A drone or a corvette: the box around its center atom `b_c` (into
/// `i2`), half sizes in the globals `u` and `v`, widened by the
/// projectile's step, holds the projectile. `None` where the original
/// throws.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29765–29782
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29845–29846
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn hit_flier(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    i2: &mut f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    *i2 = vehicle(state, world)?.b_c?;
    let center = *i2;
    let (half_width, half_height) = if vehicle(state, world)?.typ == DRONE {
        DRONE_REACH
    } else {
        CORVETTE_REACH
    };
    state.horizontal_contact = half_width;
    state.vertical_contact = half_height;
    let flown = projectile(world, index)?;
    let atoms = &world.atoms;
    let (half_width, half_height) = (state.horizontal_contact, state.vertical_contact);
    if flown.position_horizontal
        >= number_at(&atoms.ax, center) - half_width - math_abs(flown.spx) / HALF + flown.spx
    {
        if flown.position_horizontal
            <= number_at(&atoms.ax, center) + half_width + math_abs(flown.spx) / HALF + flown.spx
        {
            if flown.position_vertical
                >= number_at(&atoms.ay, center) - half_height - math_abs(flown.spy) / HALF
                    + flown.spy
            {
                if flown.position_vertical
                    <= number_at(&atoms.ay, center)
                        + half_height
                        + math_abs(flown.spy) / HALF
                        + flown.spy
                {
                    push_flier(state, world, events, index, center, clock)?;
                }
            }
        }
    }
    Some(())
}

/// The flier's atoms `b_c` and `b_c1` to `b_c3` take the push (in `u`
/// and `v`) and wake, it loses health, the projectile hides, sparks fly
/// and it sounds: a drone also says it is hurt while alive.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29783–29844
fn push_flier(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    center: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    state.ok = true;
    let share = if vehicle(state, world)?.typ == DRONE {
        DRONE_PUSH
    } else {
        CORVETTE_PUSH
    };
    let flown = projectile(world, index)?;
    state.horizontal_contact = flown.spx * flown.power * share * flown.knockback_multiplier;
    state.vertical_contact = flown.spy * flown.power * share * flown.knockback_multiplier;
    let driven = vehicle(state, world)?;
    let parts = [Some(center), driven.b_c1, driven.b_c2, driven.b_c3];
    for part in parts {
        add_speed(
            world,
            part,
            state.horizontal_contact,
            state.vertical_contact,
        )?;
    }
    for part in parts {
        write(&mut world.atoms.aio, part, ScriptValue::Boolean(true))?;
    }
    let power = projectile(world, index)?.power;
    vehicle_mut(state, world)?.hea -= power * DAMAGE_PER_POWER;
    for part in parts {
        reset_sleep_time(world, part)?;
    }
    projectile_mut(world, index)?.visible = false;
    spray_sparks(state, world, events, index)?;
    if vehicle(state, world)?.typ == DRONE {
        if !vehicle(state, world)?.dead {
            let time = clock();
            events.push(Event::Bullet(BulletEvent::DroneHurtSay(state.i3, time)));
        }
        let flown = projectile(world, index)?;
        let (horizontal, vertical) = (flown.position_horizontal, flown.position_vertical);
        if state.random()? > SOUND_CHOICE {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::CapsuleHit1,
                horizontal,
                vertical,
            )?;
        } else {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::CapsuleHit2,
                horizontal,
                vertical,
            )?;
        }
    } else {
        let flown = projectile(world, index)?;
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::MetalHit,
            flown.position_horizontal,
            flown.position_vertical,
        )?;
    }
    Some(())
}
