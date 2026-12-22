//! Projectiles breaking lamps (frame2.js:29954–30000); the lamp's
//! break is [`light`].
use crate::atom::World;
use crate::barrel::number_at;
use crate::bullet_logic::kinds::HAND_GRENADE;
use crate::bullet_logic::lamps::light::shot_light;
use crate::bullet_logic::pass::Pass;
use crate::contact::{Events, State, js_max};
use crate::effect::{METAL_EFFECT, effect};
use crate::physics::math_abs;
use crate::projectile::{projectile, projectile_mut};
use crate::trace::check_cross;

pub(crate) mod light;

/// Half the side of a lamp's square: the reach test and both diagonals
/// the projectile's step must cross.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29959–29974
const LAMP_REACH: f64 = 20.0;

/// The halving of the projectile's speed that steps back to where the
/// sparks fly.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29981–29987
const HALF: f64 = 2.0;

/// Speeds of the six metal sparks of a broken lamp per unit of the
/// projectile's speed times its power, horizontal and vertical.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29981–29987
const SPARK_SPEEDS: [(f64, f64); 6] = [
    (0.04, 0.04),
    (0.05, 0.05),
    (0.1, 0.1),
    (0.09, 0.04),
    (0.1, 0.05),
    (0.2, 0.1),
];

/// Power a projectile loses breaking a lamp.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29989–29989
const LAMP_POWER_COST: f64 = 1.5;

/// Power under which a projectile stops at the lamp.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29991–29991
const LEAST_POWER: f64 = 0.4;

/// With lamps breakable, every lit lamp near the projectile's step is
/// tested, unless the projectile is a hand grenade; the loop variable is
/// `bullet_logic`'s local `i2`. `clock` is `getTimer()`, which the light
/// map redraw reads. `None` where the original throws: a missing
/// projectile or flare, a failing effect, or a missing draw.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29954–29963
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29998–30000
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn lamp_hits(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
    i2: &mut f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let index = pass.index;
    if state.allow_light_break {
        if projectile(world, index)?.cclass != HAND_GRENADE {
            *i2 = 0.0;
            while *i2 < state.lampstotal {
                if number_at(&state.lamps_power2, *i2) > 0.0 {
                    let flown = projectile(world, index)?;
                    let lamp_horizontal = number_at(&state.lamps_x, *i2);
                    let lamp_vertical = number_at(&state.lamps_y, *i2);
                    let step_horizontal = math_abs(flown.flight.lx.to_number() - flown.nx);
                    let step_vertical = math_abs(flown.flight.ly.to_number() - flown.ny);
                    if flown.nx > lamp_horizontal - LAMP_REACH - step_horizontal {
                        if flown.nx < lamp_horizontal + LAMP_REACH + step_horizontal {
                            if flown.ny > lamp_vertical - LAMP_REACH - step_vertical {
                                if flown.ny < lamp_vertical + LAMP_REACH + step_vertical {
                                    break_lamp(state, world, events, index, *i2, clock)?;
                                }
                            }
                        }
                    }
                }
                *i2 += 1.0;
            }
        }
    }
    Some(())
}

/// When the step crosses either diagonal of the lamp's square, sparks
/// fly, the projectile loses power and stops when little is left, and
/// the lamp breaks.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29964–29997
fn break_lamp(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    lamp: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let flown = projectile(world, index)?;
    let (last_horizontal, last_vertical, horizontal, vertical) = (
        flown.flight.lx.to_number(),
        flown.flight.ly.to_number(),
        flown.nx,
        flown.ny,
    );
    let lamp_horizontal = number_at(&state.lamps_x, lamp);
    let lamp_vertical = number_at(&state.lamps_y, lamp);
    let is_crossed = check_cross(
        state,
        last_horizontal,
        last_vertical,
        horizontal,
        vertical,
        lamp_horizontal - LAMP_REACH,
        lamp_vertical - LAMP_REACH,
        lamp_horizontal + LAMP_REACH,
        lamp_vertical + LAMP_REACH,
        index,
    ) || check_cross(
        state,
        last_horizontal,
        last_vertical,
        horizontal,
        vertical,
        lamp_horizontal + LAMP_REACH,
        lamp_vertical - LAMP_REACH,
        lamp_horizontal - LAMP_REACH,
        lamp_vertical + LAMP_REACH,
        index,
    );
    if is_crossed {
        for (share_horizontal, share_vertical) in SPARK_SPEEDS {
            let flown = projectile(world, index)?;
            let (spark_horizontal, spark_vertical, first, second) = (
                flown.position_horizontal - flown.spx / HALF,
                flown.position_vertical - flown.spy / HALF,
                flown.spx * flown.power * share_horizontal,
                flown.spy * flown.power * share_vertical,
            );
            effect(
                state,
                world,
                events,
                spark_horizontal,
                spark_vertical,
                METAL_EFFECT,
                first,
                second,
            )?;
        }
        let flown = projectile_mut(world, index)?;
        flown.power = js_max(0.0, flown.power - LAMP_POWER_COST);
        if flown.power < LEAST_POWER {
            flown.visible = false;
        }
        shot_light(state, world, events, lamp, clock)?;
    }
    Some(())
}
