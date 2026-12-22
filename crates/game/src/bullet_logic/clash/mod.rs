//! Projectiles meeting projectiles in flight: a rail crossing an enemy
//! plasma ball here, and a projectile hitting a grenade in
//! [`grenades`].
use crate::atom::{World, slot};
use crate::bullet_logic::ignore::is_ignored;
use crate::bullet_logic::kinds::{PLASMA, RAIL};
use crate::bullet_logic::pass::Pass;
use crate::contact::{Events, State};
use crate::effect::{METAL_EFFECT, effect};
use crate::physics::{dist2_d, vector_dist2_d};
use crate::projectile::{PLAYER_KIND, projectile, projectile_mut};
use crate::script_value::ScriptValue;

pub(crate) mod grenades;

/// Half the length of the segment across a plasma ball that a rail
/// crosses.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28482–28486
const PLASMA_HALF_WIDTH: f64 = 10.0;

/// Slack of the bounding box tests of the crossing.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28514–28522
const CROSS_SLACK: f64 = 1.0;

/// `$сI0рp` of a projectile that started inside a wall.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28524–28524
const STARTED_INSIDE: f64 = -2.0;

/// Share of the rail's power the plasma ball loses.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28535–28535
const PLASMA_LOSS: f64 = 0.5;

/// Power the rail loses per unit of the plasma ball's power.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28538–28538
const RAIL_LOSS: f64 = 3.0;

/// Power below which a projectile of the clash is spent.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28540–28546
const SPENT_POWER: f64 = 0.5;

/// Share of the speed the sparks of the clash start behind the crossing.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28552–28554
const CLASH_BACK: f64 = 0.1;

/// Speed of the sparks of the clash per unit of speed and power.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28552–28554
const CLASH_SPARK_SPEED: f64 = 0.06;

/// `(first<second ?first:second)`: the second when they compare
/// unordered or equal.
fn lesser(first: f64, second: f64) -> f64 {
    if first < second {
        first
    } else {
        second
    }
}

/// `(first>second ?first:second)`: the second when they compare
/// unordered or equal.
fn greater(first: f64, second: f64) -> f64 {
    if first > second {
        first
    } else {
        second
    }
}

/// `puls[index]!=null&&puls[index].visible==true`.
pub(crate) fn is_present(world: &World, index: f64) -> bool {
    projectile(world, index).is_some_and(|found| found.visible)
}

/// `mens[puls[index].master].team`. `None` where the original throws on
/// a missing projectile or character.
pub(crate) fn master_team(world: &World, index: f64) -> Option<f64> {
    let master = projectile(world, index)?.master;
    Some(world.mens.get(slot(master)?)?.team)
}

/// A rail crossing an enemy plasma ball that does not ignore the rail's
/// owner: both lose power, a spent one stops, and three metal effects
/// fly back from the crossing, which goes to `rx`, `ry`. `None` where
/// the original throws or an effect does.
///
/// The globals `xx2`, `yy2` take `lx`, `ly`, which are `undefined`
/// before the rail's first step; they hold `Number(undefined)`, NaN, as
/// no use of `xx2` or `yy2` in the original tells `undefined` from NaN.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:28462–28556
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn rail_clash(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
) -> Option<()> {
    let index = pass.index;
    if projectile(world, index)?.cclass == RAIL {
        let mut other = 0.0;
        while other <= state.pulsmax {
            if index != other {
                if is_present(world, other) {
                    if master_team(world, other)? != master_team(world, index)? {
                        let master = projectile(world, index)?.master;
                        if !is_ignored(state, world, other, PLAYER_KIND, master)? {
                            if projectile(world, other)?.cclass == PLASMA {
                                cross_plasma(state, world, events, pass, other)?;
                            }
                        }
                    }
                }
            }
            other += 1.0;
        }
    }
    Some(())
}

/// The body of [`rail_clash`] for plasma ball `other`, frame2.js:
/// 28472–28555.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn cross_plasma(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
    other: f64,
) -> Option<()> {
    let index = pass.index;
    let rail = projectile(world, index)?;
    pass.rx = ScriptValue::Number(rail.nx - rail.flight.lx.to_number());
    pass.ry = ScriptValue::Number(rail.ny - rail.flight.ly.to_number());
    state.xx = vector_dist2_d(pass.rx.to_number(), pass.ry.to_number());
    pass.rx = ScriptValue::Number(pass.rx.to_number() / state.xx);
    pass.ry = ScriptValue::Number(pass.ry.to_number() / state.xx);
    let plasma = projectile(world, other)?;
    state.vehicle_kinds.x3 = plasma.nx + pass.ry.to_number() * PLASMA_HALF_WIDTH;
    state.vehicle_kinds.y3 = plasma.ny - pass.rx.to_number() * PLASMA_HALF_WIDTH;
    state.x4 = plasma.nx - pass.ry.to_number() * PLASMA_HALF_WIDTH;
    state.y4 = plasma.ny + pass.rx.to_number() * PLASMA_HALF_WIDTH;
    let rail = projectile(world, index)?;
    state.xx = rail.nx;
    state.yy = rail.ny;
    state.xx2 = rail.flight.lx.to_number();
    state.yy2 = rail.flight.ly.to_number();
    pass.rx = ScriptValue::Undefined;
    pass.ry = ScriptValue::Undefined;
    let x3 = state.vehicle_kinds.x3;
    let y3 = state.vehicle_kinds.y3;
    state.vertical_contact = ((state.xx - state.xx2) * (y3 - state.yy2)
        + (state.yy - state.yy2) * (state.xx2 - x3))
        / ((state.yy - state.yy2) * (state.x4 - x3) - (state.xx - state.xx2) * (state.y4 - y3));
    state.retux = x3 + (state.x4 - x3) * state.vertical_contact;
    state.retuy = y3 + (state.y4 - y3) * state.vertical_contact;
    if lesser(state.xx2, state.xx) - CROSS_SLACK <= state.retux {
        if greater(state.xx2, state.xx) + CROSS_SLACK >= state.retux {
            if lesser(state.yy2, state.yy) - CROSS_SLACK <= state.retuy {
                if greater(state.yy2, state.yy) + CROSS_SLACK >= state.retuy {
                    if lesser(x3, state.x4) - CROSS_SLACK <= state.retux {
                        if greater(x3, state.x4) + CROSS_SLACK >= state.retux {
                            if lesser(y3, state.y4) - CROSS_SLACK <= state.retuy {
                                if greater(y3, state.y4) + CROSS_SLACK >= state.retuy {
                                    if pass.side != STARTED_INSIDE {
                                        if is_nearer_hit(state, world, pass)? {
                                            spend_clash(state, world, events, pass, other)?;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// `undefined==rx||dist2_d(rx,ry,lx,ly)>dist2_d(retux,retuy,lx,ly)`:
/// no hit yet, or the crossing is nearer the step's start than the hit
/// (frame2.js:28525–28527).
fn is_nearer_hit(state: &State, world: &World, pass: &Pass) -> Option<bool> {
    if pass.rx.is_loosely_null() {
        return Some(true);
    }
    let rail = projectile(world, pass.index)?;
    let start_horizontal = rail.flight.lx.to_number();
    let start_vertical = rail.flight.ly.to_number();
    Some(
        dist2_d(
            pass.rx.to_number(),
            pass.ry.to_number(),
            start_horizontal,
            start_vertical,
        ) > dist2_d(state.retux, state.retuy, start_horizontal, start_vertical),
    )
}

/// The rail and plasma ball `other` take each other's power at the
/// crossing (frame2.js:28528–28555).
fn spend_clash(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
    other: f64,
) -> Option<()> {
    let index = pass.index;
    pass.rx = ScriptValue::Number(state.retux);
    pass.ry = ScriptValue::Number(state.retuy);
    state.cx = projectile(world, other)?.power;
    let rail_power = projectile(world, index)?.power;
    if rail_power > 0.0 {
        projectile_mut(world, other)?.power -= rail_power * PLASMA_LOSS;
    }
    if state.cx > 0.0 {
        projectile_mut(world, index)?.power -= state.cx * RAIL_LOSS;
    }
    if projectile(world, other)?.power < SPENT_POWER {
        let plasma = projectile_mut(world, other)?;
        plasma.life = plasma.maxbulletlife + 1.0;
        plasma.power = 0.0;
    }
    if projectile(world, index)?.power < SPENT_POWER {
        let rail = projectile_mut(world, index)?;
        rail.visible = false;
        rail.power = 0.0;
    }
    clash_spark(state, world, events, pass)?;
    clash_spark(state, world, events, pass)?;
    clash_spark(state, world, events, pass)?;
    Some(())
}

/// One of the three metal effects of [`spend_clash`], flying back from
/// the crossing against the rail's speed.
fn clash_spark(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
) -> Option<()> {
    let rail = projectile(world, pass.index)?;
    let horizontal = pass.rx.to_number() - rail.spx * CLASH_BACK;
    let vertical = pass.ry.to_number() - rail.spy * CLASH_BACK;
    let speed_horizontal = -rail.spx * rail.power * CLASH_SPARK_SPEED;
    let speed_vertical = -rail.spy * rail.power * CLASH_SPARK_SPEED;
    effect(
        state,
        world,
        events,
        horizontal,
        vertical,
        METAL_EFFECT,
        speed_horizontal,
        speed_vertical,
    )
}
