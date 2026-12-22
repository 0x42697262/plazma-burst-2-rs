//! A projectile entering or leaving water: bubbles while in a water
//! region with friction, a splash where it enters and where it leaves.
use crate::atom::World;
use crate::barrel::number_at;
use crate::bullet_logic::pass::Pass;
use crate::contact::{Events, State};
use crate::effect::{BUBBLE_EFFECT, SPLASH_EFFECT, effect};
use crate::projectile::{projectile, projectile_mut};
use crate::script_value::{ScriptValue, read};

/// Halves of the projectile's speed step back to where it left the
/// water.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29612–29612
const HALF: f64 = 2.0;

/// The global `ok` ends `false` when the projectile lies in a water
/// region with friction; `inwater` follows. `i2` is `bullet_logic`'s
/// local, left at the water count. `None` where the original throws: a
/// missing projectile or a failing effect.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29588–29594
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29607–29615
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn water_entry(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
    i2: &mut f64,
) -> Option<()> {
    let index = pass.index;
    state.ok = true;
    *i2 = 0.0;
    while *i2 < state.watertotal {
        let water = &world.water;
        let flown = projectile(world, index)?;
        let left = number_at(&water.wax, *i2);
        let top = number_at(&water.way, *i2);
        if flown.position_horizontal > left {
            if flown.position_horizontal < left + number_at(&water.waw, *i2) {
                if flown.position_vertical > top {
                    if flown.position_vertical < top + number_at(&water.wah, *i2) {
                        if read(&water.wa_friction, *i2).is_truthy() {
                            enter_water(state, world, events, index, *i2)?;
                        }
                    }
                }
            }
        }
        *i2 += 1.0;
    }
    if state.ok {
        if projectile(world, index)?.inwater.is_truthy() {
            projectile_mut(world, index)?.inwater = ScriptValue::Boolean(false);
            let flown = projectile(world, index)?;
            let (horizontal, vertical, speed_vertical) = (
                flown.position_horizontal - flown.spx / HALF,
                flown.position_vertical - flown.spy / HALF,
                flown.spy,
            );
            effect(
                state,
                world,
                events,
                horizontal,
                vertical,
                SPLASH_EFFECT,
                0.0,
                speed_vertical,
            )?;
        }
    }
    Some(())
}

/// The body for a water region `water` with friction holding the
/// projectile: a bubble on a fast computer, `ok` cleared, and a splash
/// at the surface when it was not in water yet.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29595–29606
fn enter_water(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    water: f64,
) -> Option<()> {
    if state.super_computer && !state.c_sim_stress {
        let flown = projectile(world, index)?;
        let (horizontal, vertical) = (flown.position_horizontal, flown.position_vertical);
        effect(
            state,
            world,
            events,
            horizontal,
            vertical,
            BUBBLE_EFFECT,
            0.0,
            0.0,
        )?;
    }
    state.ok = false;
    if projectile(world, index)?
        .inwater
        .loosely_equals_boolean(false)
    {
        let flown = projectile(world, index)?;
        let (horizontal, surface, speed_vertical) = (
            flown.position_horizontal,
            number_at(&world.water.way, water),
            flown.spy,
        );
        effect(
            state,
            world,
            events,
            horizontal,
            surface,
            SPLASH_EFFECT,
            0.0,
            speed_vertical,
        )?;
        projectile_mut(world, index)?.inwater = ScriptValue::Boolean(true);
    }
    Some(())
}
