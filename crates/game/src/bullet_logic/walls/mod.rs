//! The crossing of a projectile's last step, from `lx, ly` to `nx, ny`,
//! with the world boxes near it and with the doors (frame2.js:29116–29356):
//! the nearest crossed side becomes the pass's hit point `rx, ry` and its
//! side; a step that starts inside a box or door hits it at its start.
//! [`doors`] is the doors' half.
use crate::atom::{World, index_value};
use crate::bullet_logic::kinds::LAUNCHED_GRENADE;
use crate::bullet_logic::pass::Pass;
use crate::contact::{Events, State, js_max, js_min};
use crate::map_load::level::Level;
use crate::physics::dist2_d;
use crate::projectile::{projectile, projectile_mut};
use crate::script_value::ScriptValue;

pub(crate) mod doors;

/// `$сI0рp` of no hit yet.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29195–29359
pub(crate) const NO_SIDE: f64 = -1.0;

/// `$сI0рp` of a step that started inside a box or door.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29193–29571
pub(crate) const INSIDE: f64 = -2.0;

/// Side 0: the top edge, hit when moving down.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29144–29146
pub(crate) const TOP_SIDE: f64 = 0.0;

/// Side 1: the right edge, hit when moving left.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29144–29153
pub(crate) const RIGHT_SIDE: f64 = 1.0;

/// Side 2: the left edge, hit when moving right.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29144–29160
pub(crate) const LEFT_SIDE: f64 = 2.0;

/// Side 3: the bottom edge, hit when moving up.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29144–29144
pub(crate) const BOTTOM_SIDE: f64 = 3.0;

/// The number of sides of a box.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29143–29143
pub(crate) const SIDE_COUNT: f64 = 4.0;

/// How far outside the step's bounds and the box a crossing still counts.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29184–29192
pub(crate) const CROSSING_TOLERANCE: f64 = 1.0;

/// `first<second ? first : second`, which unlike `Math.min` picks
/// `second` when either is NaN.
pub(crate) fn lesser(first: f64, second: f64) -> f64 {
    if first < second {
        return first;
    }
    second
}

/// `first>second ? first : second`, which unlike `Math.max` picks
/// `second` when either is NaN.
pub(crate) fn greater(first: f64, second: f64) -> f64 {
    if first > second {
        return first;
    }
    second
}

/// The projectile's step: `lx`, `ly` as numbers (`undefined` reads NaN)
/// and `nx`, `ny`.
pub(crate) fn step(world: &World, index: f64) -> Option<(f64, f64, f64, f64)> {
    let bullet = projectile(world, index)?;
    Some((
        bullet.flight.lx.to_number(),
        bullet.flight.ly.to_number(),
        bullet.nx,
        bullet.ny,
    ))
}

/// `v`, `retux` and `retuy`: where the line through the step (`xx2, yy2`
/// to `xx, yy`) crosses the edge `x3, y3` to `x4, y4`, as the fraction
/// `v` along the edge and its point.
pub(crate) fn cross_edge(state: &mut State) -> (f64, f64) {
    let x3 = state.vehicle_kinds.x3;
    let y3 = state.vehicle_kinds.y3;
    state.vertical_contact = ((state.xx - state.xx2) * (y3 - state.yy2)
        + (state.yy - state.yy2) * (state.xx2 - x3))
        / ((state.yy - state.yy2) * (state.x4 - x3) - (state.xx - state.xx2) * (state.y4 - y3));
    state.retux = x3 + (state.x4 - x3) * state.vertical_contact;
    state.retuy = y3 + (state.y4 - y3) * state.vertical_contact;
    (state.retux, state.retuy)
}

/// Whether the crossing `retux, retuy` lies within the step's bounds
/// (`xx2, yy2` to `xx, yy`), one unit of tolerance around.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn is_within_step(state: &State) -> bool {
    if lesser(state.xx2, state.xx) - CROSSING_TOLERANCE <= state.retux {
        if greater(state.xx2, state.xx) + CROSSING_TOLERANCE >= state.retux {
            if lesser(state.yy2, state.yy) - CROSSING_TOLERANCE <= state.retuy {
                if greater(state.yy2, state.yy) + CROSSING_TOLERANCE >= state.retuy {
                    return true;
                }
            }
        }
    }
    false
}

/// Whether the crossing is nearer the step's start `lx, ly` than the
/// hit found so far, or is the first: `$сI0рp==-1||dist(rx,ry,lx,ly) >
/// dist(retux,retuy,lx,ly)`.
pub(crate) fn is_nearer(state: &State, world: &World, pass: &Pass) -> Option<bool> {
    if pass.side == NO_SIDE {
        return Some(true);
    }
    let (start_horizontal, start_vertical, _, _) = step(world, pass.index)?;
    Some(
        dist2_d(
            pass.rx.to_number(),
            pass.ry.to_number(),
            start_horizontal,
            start_vertical,
        ) > dist2_d(state.retux, state.retuy, start_horizontal, start_vertical),
    )
}

/// Whether the side faces the projectile's speed.
pub(crate) fn faces_speed(world: &World, index: f64, side: f64) -> Option<bool> {
    let bullet = projectile(world, index)?;
    Some(
        (bullet.spx > 0.0 && side == LEFT_SIDE)
            || (bullet.spx < 0.0 && side == RIGHT_SIDE)
            || (bullet.spy > 0.0 && side == TOP_SIDE)
            || (bullet.spy < 0.0 && side == BOTTOM_SIDE),
    )
}

/// A projectile that is not a launched grenade crosses the boxes near
/// it, then the doors. Returns whether it is not a launched grenade: the
/// block this test opens runs on to frame2.js:29615, so the caller runs
/// the wall hit set up (29359–29365) and the next block inside it only
/// when this returns `true`. `None` where the original throws, or where
/// a door's `onshot` trigger stops the trigger runner (see
/// [`doors::cross_doors`]).
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29116–29123
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29229–29231
pub(crate) fn cross_walls(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    pass: &mut Pass,
) -> Option<bool> {
    if projectile(world, pass.index)?.cclass != LAUNCHED_GRENADE {
        cross_boxes(state, world, pass)?;
        doors::cross_doors(state, world, level, events, clock, pass)?;
        return Some(true);
    }
    Some(false)
}

/// `$MMMТpT.length` of the box list of the projectile's cell, which
/// throws where the cell is `undefined` (a NaN row).
///
/// Original: loop in `$еНcОсI`, game/scripts/frame2.js:29127–29127
const CELL_LENGTH_LINE: u32 = 29127;

/// The box list of the grid cell at a point (`$MMMТpT`, frame2.js:29124),
/// which the loop reads at each step; nothing in the loop changes the
/// grid. `Err` with the line where the original throws: a NaN column in
/// `get_near_box_bsp_at`, a NaN row at the list's `length`.
fn near_boxes(state: &State, horizontal: f64, vertical: f64) -> Result<&[usize], u32> {
    let (mut column, mut row) = (horizontal, vertical);
    state
        .spatial
        .cell_boxes(&mut column, &mut row, CELL_LENGTH_LINE)
}

/// `list[wall]`: NaN where the original reads `undefined`.
fn edge(list: &[f64], wall: usize) -> f64 {
    list.get(wall)
        .copied()
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
}

/// The box `wall`'s left, top, width and height.
fn rectangle(state: &State, wall: usize) -> (f64, f64, f64, f64) {
    let spatial = &state.spatial;
    (
        edge(&spatial.boxx, wall),
        edge(&spatial.boxy, wall),
        edge(&spatial.boxw, wall),
        edge(&spatial.boxh, wall),
    )
}

/// Each box of the grid cell at the projectile, other than the one it
/// last hit, whose rectangle overlaps the step's bounds: each side facing
/// the speed that the step crosses becomes the hit if it is the nearest;
/// with no hit yet, a step starting inside the box hits it there.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:29124–29228
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn cross_boxes(state: &mut State, world: &mut World, pass: &mut Pass) -> Option<()> {
    let bullet = projectile(world, pass.index)?;
    let (horizontal, vertical) = (bullet.position_horizontal, bullet.position_vertical);
    if let Err(line) = near_boxes(state, horizontal, vertical) {
        return crate::thrown::throw(state, crate::thrown::FRAME_SCRIPT, line);
    }
    let mut position = 0;
    while position < near_boxes(state, horizontal, vertical).ok()?.len() {
        let wall = *near_boxes(state, horizontal, vertical)
            .ok()?
            .get(position)?;
        let wall_value = index_value(wall)?;
        if projectile(world, pass.index)?.lastinbox != wall_value {
            let (start_horizontal, start_vertical, end_horizontal, end_vertical) =
                step(world, pass.index)?;
            let (left, top, width, height) = rectangle(state, wall);
            if js_max(start_horizontal, end_horizontal) >= left {
                if js_min(start_horizontal, end_horizontal) <= left + width {
                    if js_max(start_vertical, end_vertical) >= top {
                        if js_min(start_vertical, end_vertical) <= top + height {
                            cross_box_sides(state, world, pass, wall)?;
                        }
                    }
                }
            }
            if pass.side == NO_SIDE {
                let bullet = projectile(world, pass.index)?;
                let start_horizontal = bullet.flight.lx;
                let start_vertical = bullet.flight.ly;
                let (left, top, width, height) = rectangle(state, wall);
                if start_horizontal.to_number() >= left {
                    if start_horizontal.to_number() <= left + width {
                        if start_vertical.to_number() >= top {
                            if start_vertical.to_number() <= top + height {
                                pass.rx = start_horizontal;
                                pass.ry = start_vertical;
                                pass.side = INSIDE;
                                projectile_mut(world, pass.index)?.lastinbox = wall_value;
                            }
                        }
                    }
                }
            }
        }
        position += 1;
    }
    Some(())
}

/// The sides of box `wall` facing the speed, `let $0ОoHс` from 0 to 3:
/// each sets the edge `x3, y3` to `x4, y4`, and a crossing within the
/// step and the box becomes the hit when it is the nearest.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn cross_box_sides(
    state: &mut State,
    world: &mut World,
    pass: &mut Pass,
    wall: usize,
) -> Option<()> {
    let wall_value = index_value(wall)?;
    let mut side = 0.0;
    while side < SIDE_COUNT {
        if faces_speed(world, pass.index, side)? {
            let (left, top, width, height) = rectangle(state, wall);
            if side == TOP_SIDE {
                state.vehicle_kinds.x3 = left;
                state.vehicle_kinds.y3 = top;
                state.x4 = left + width;
                state.y4 = top;
            } else if side == RIGHT_SIDE {
                state.vehicle_kinds.x3 = left + width;
                state.vehicle_kinds.y3 = top;
                state.x4 = left + width;
                state.y4 = top + height;
            } else if side == LEFT_SIDE {
                state.vehicle_kinds.x3 = left;
                state.vehicle_kinds.y3 = top;
                state.x4 = left;
                state.y4 = top + height;
            } else {
                state.vehicle_kinds.x3 = left;
                state.vehicle_kinds.y3 = top + height;
                state.x4 = left + width;
                state.y4 = top + height;
            }
            let (crossing_horizontal, crossing_vertical) = cross_edge(state);
            if is_within_step(state) {
                if left - CROSSING_TOLERANCE <= crossing_horizontal {
                    if left + CROSSING_TOLERANCE + width >= crossing_horizontal {
                        if top - CROSSING_TOLERANCE <= crossing_vertical {
                            if top + CROSSING_TOLERANCE + height >= crossing_vertical {
                                if pass.side != INSIDE {
                                    if is_nearer(state, world, pass)? {
                                        pass.rx = ScriptValue::Number(state.retux);
                                        pass.ry = ScriptValue::Number(state.retuy);
                                        pass.side = side;
                                        projectile_mut(world, pass.index)?.lastinbox = wall_value;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        side += 1.0;
    }
    Some(())
}
