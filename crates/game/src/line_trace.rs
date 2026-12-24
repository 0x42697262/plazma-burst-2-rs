//! Line-of-sight traces: a segment against world boxes, doors, pushers,
//! wrecks, allies and the barrels near them. Each clips the segment to
//! one rectangle at a time in the globals `min_x` to `max_y`, as the
//! original does, and reports `false` at the first rectangle it meets.
use crate::atom::{World, element, slot};
use crate::contact::State;
use crate::physics::{dist2_d, math_abs};
use crate::script_value::read;

/// Smallest horizontal extent for which the segment is treated as a line
/// of finite slope.
///
/// Original: literal in `$МАрМcl`, game/scripts/frame2.js:18808–18808
const VERTICAL_SEGMENT_LIMIT: f64 = 0.000_000_1;

/// The four parameters of a trace.
#[derive(Debug, Clone, Copy)]
struct Segment {
    first_horizontal: f64,
    first_vertical: f64,
    second_horizontal: f64,
    second_vertical: f64,
}

/// Both ends lie beyond one side of the rectangle in the globals
/// `a_rectangle_*`: the four `continue` tests of every trace.
///
/// Original: tests in `$МАрМcl`, game/scripts/frame2.js:18764–18778
fn is_beside(state: &State, segment: Segment) -> bool {
    (segment.first_horizontal < state.a_rectangle_min_x
        && segment.second_horizontal < state.a_rectangle_min_x)
        || (segment.first_horizontal > state.a_rectangle_max_x
            && segment.second_horizontal > state.a_rectangle_max_x)
        || (segment.first_vertical < state.a_rectangle_min_y
            && segment.second_vertical < state.a_rectangle_min_y)
        || (segment.first_vertical > state.a_rectangle_max_y
            && segment.second_vertical > state.a_rectangle_max_y)
}

/// Clip the segment to the rectangle and report whether anything is left.
///
/// Original: block in `$МАрМcl`, game/scripts/frame2.js:18780–18839
fn is_clipped_inside(state: &mut State, segment: Segment) -> bool {
    if segment.first_horizontal > segment.second_horizontal {
        state.min_x = segment.second_horizontal;
        state.max_x = segment.first_horizontal;
    } else {
        state.min_x = segment.first_horizontal;
        state.max_x = segment.second_horizontal;
    }
    if state.max_x > state.a_rectangle_max_x {
        state.max_x = state.a_rectangle_max_x;
    }
    if state.min_x < state.a_rectangle_min_x {
        state.min_x = state.a_rectangle_min_x;
    }
    state.min_y = segment.first_vertical;
    state.max_y = segment.second_vertical;
    state.dx = segment.second_horizontal - segment.first_horizontal;
    if math_abs(state.dx) > VERTICAL_SEGMENT_LIMIT {
        state.slope = (segment.second_vertical - segment.first_vertical) / state.dx;
        state.intercept = segment.first_vertical - state.slope * segment.first_horizontal;
        state.min_y = state.slope * state.min_x + state.intercept;
        state.max_y = state.slope * state.max_x + state.intercept;
    }
    if state.min_y > state.max_y {
        state.tmp2 = state.max_y;
        state.max_y = state.min_y;
        state.min_y = state.tmp2;
    }
    if state.max_y > state.a_rectangle_max_y {
        state.max_y = state.a_rectangle_max_y;
    }
    if state.min_y < state.a_rectangle_min_y {
        state.min_y = state.a_rectangle_min_y;
    }
    state.min_x <= state.max_x && state.min_y <= state.max_y
}

/// The segment meets the rectangle in the globals `a_rectangle_*`.
fn meets_rectangle(state: &mut State, segment: Segment) -> bool {
    !is_beside(state, segment) && is_clipped_inside(state, segment)
}

/// Load box `tracer_i4`, or door `tracer_i4-boxestotal`, into the
/// rectangle globals.
///
/// Original: block in `$МАрМcl`, game/scripts/frame2.js:18749–18762
fn load_box_or_door(state: &mut State) -> Option<()> {
    if state.tracer_i4 < state.boxestotal {
        let current = slot(state.tracer_i4)?;
        let spatial = &state.spatial;
        state.a_rectangle_min_x = *spatial.boxx.get(current)?;
        state.a_rectangle_min_y = *spatial.boxy.get(current)?;
        state.a_rectangle_max_x = spatial.boxx.get(current)? + spatial.boxw.get(current)?;
        state.a_rectangle_max_y = spatial.boxy.get(current)? + spatial.boxh.get(current)?;
    } else {
        load_door(state, state.tracer_i4 - state.boxestotal)?;
    }
    Some(())
}

fn load_door(state: &mut State, index: f64) -> Option<()> {
    let door = state.doors.get(slot(index)?)?;
    state.a_rectangle_min_x = door.position_horizontal;
    state.a_rectangle_min_y = door.position_vertical;
    state.a_rectangle_max_x = door.position_horizontal + door.width;
    state.a_rectangle_max_y = door.position_vertical + door.height;
    Some(())
}

/// A number element, NaN where the original reads `undefined`.
fn number_at(list: &[f64], key: f64) -> f64 {
    element(list, key).unwrap_or(crate::script_value::UNDEFINED_NUMBER)
}

/// Whether the segment misses every world box, door and the large atoms
/// of destroyed vehicles still in use. `None` where the original reads a
/// property of a missing object.
///
/// Original: `$МАрМcl`, game/scripts/frame2.js:18745–18933
/// Flash: `TraceLine`, `flash/pb2_re34_fla/MainTimeline.as:17202`
pub fn trace_line(
    state: &mut State,
    world: &World,
    first_horizontal: f64,
    first_vertical: f64,
    second_horizontal: f64,
    second_vertical: f64,
) -> Option<bool> {
    let segment = Segment {
        first_horizontal,
        first_vertical,
        second_horizontal,
        second_vertical,
    };
    state.tracer_i4 = 0.0;
    while state.tracer_i4 < state.boxestotal + state.doorstotal {
        load_box_or_door(state)?;
        if meets_rectangle(state, segment) {
            return Some(false);
        }
        state.tracer_i4 += 1.0;
    }
    state.tracer_i4 = 0.0;
    while state.tracer_i4 < state.atotal {
        if wreck_atom_meets(state, world, segment)? {
            return Some(false);
        }
        state.tracer_i4 += 1.0;
    }
    Some(true)
}

/// Atom `tracer_i4` of a destroyed vehicle in use, larger than 40 units,
/// meets the segment. Each rectangle edge is written just before its test,
/// as the original does.
///
/// Original: block in `$МАрМcl`, game/scripts/frame2.js:18843–18929
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original nested tests and their order of writes"
)]
fn wreck_atom_meets(state: &mut State, world: &World, segment: Segment) -> Option<bool> {
    let atom = state.tracer_i4;
    let atoms = &world.atoms;
    if !read(&atoms.aio, atom).loosely_equals_number(-1.0) {
        if number_at(&atoms.arad, atom) > 40.0 {
            let owner = number_at(&atoms.aof, atom);
            let base = state.owner_base_vehicles;
            if owner >= base
                && owner < base + state.owner_range
                && world.vehicles.get(slot(owner - base)?)?.dead
            {
                if world.vehicles.get(slot(owner - base)?)?.io {
                    let radius = number_at(&atoms.arad, atom);
                    state.a_rectangle_min_x = number_at(&atoms.ax, atom) - radius;
                    if segment.first_horizontal < state.a_rectangle_min_x
                        && segment.second_horizontal < state.a_rectangle_min_x
                    {
                        return Some(false);
                    }
                    state.a_rectangle_max_x = number_at(&atoms.ax, atom) + radius;
                    if segment.first_horizontal > state.a_rectangle_max_x
                        && segment.second_horizontal > state.a_rectangle_max_x
                    {
                        return Some(false);
                    }
                    state.a_rectangle_min_y = number_at(&atoms.ay, atom) - radius;
                    if segment.first_vertical < state.a_rectangle_min_y
                        && segment.second_vertical < state.a_rectangle_min_y
                    {
                        return Some(false);
                    }
                    state.a_rectangle_max_y = number_at(&atoms.ay, atom) + radius;
                    if segment.first_vertical > state.a_rectangle_max_y
                        && segment.second_vertical > state.a_rectangle_max_y
                    {
                        return Some(false);
                    }
                    return Some(is_clipped_inside(state, segment));
                }
            }
        }
    }
    Some(false)
}

/// Whether the segment misses every world box, door and pusher. A
/// pusher's rectangle is its stored edges, `pushw` and `pushh` being the
/// right and bottom edges.
///
/// Original: `$МIMlMО`, game/scripts/frame2.js:19042–19151
/// Flash: `TraceLineF`, `flash/pb2_re34_fla/MainTimeline.as:17499`
pub fn trace_line_f(
    state: &mut State,
    world: &World,
    first_horizontal: f64,
    first_vertical: f64,
    second_horizontal: f64,
    second_vertical: f64,
) -> Option<bool> {
    let segment = Segment {
        first_horizontal,
        first_vertical,
        second_horizontal,
        second_vertical,
    };
    state.tracer_i4 = 0.0;
    while state.tracer_i4 < state.boxestotal + state.doorstotal + state.pushstotal {
        if state.tracer_i4 < state.boxestotal {
            load_box_or_door(state)?;
        } else if state.tracer_i4 - state.boxestotal < state.doorstotal {
            load_door(state, state.tracer_i4 - state.boxestotal)?;
        } else {
            let pusher = state.tracer_i4 - state.boxestotal - state.doorstotal;
            let pushers = &world.pushers;
            state.a_rectangle_min_x = element(&pushers.pushx, pusher)?;
            state.a_rectangle_min_y = element(&pushers.pushy, pusher)?;
            state.a_rectangle_max_x = element(&pushers.pushw, pusher)?;
            state.a_rectangle_max_y = element(&pushers.pushh, pusher)?;
        }
        if meets_rectangle(state, segment) {
            return Some(false);
        }
        state.tracer_i4 += 1.0;
    }
    Some(true)
}

/// Whether the segment of player `by`'s shot misses every teammate it
/// does not hunt and that does not hunt it, and every live barrel a
/// teammate stands within 150 units of. Teams are ignored with team 0 or
/// `pro_bots`, barrels only with team 0.
///
/// Original: `$АОlTО1`, game/scripts/frame2.js:19245–19447
/// Flash: `TraceAllyLine`, `flash/pb2_re34_fla/MainTimeline.as:17696`
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub fn trace_ally_line(
    state: &mut State,
    world: &World,
    by: f64,
    first_horizontal: f64,
    first_vertical: f64,
    second_horizontal: f64,
    second_vertical: f64,
) -> Option<bool> {
    let segment = Segment {
        first_horizontal,
        first_vertical,
        second_horizontal,
        second_vertical,
    };
    let shooter = world.mens.get(slot(by)?)?;
    state.tracer_i4 = 0.0;
    while state.tracer_i4 < state.playerstotal {
        let other = world.mens.get(slot(state.tracer_i4)?)?;
        if state.tracer_i4 != by {
            if shooter.team == other.team && shooter.team != 0.0 && !state.pro_bots {
                if state.tracer_i4 != shooter.hunt {
                    if by != other.hunt {
                        if !other.dying {
                            state.a_rectangle_min_x =
                                other.position_horizontal - other.tox.abs() - 10.0 - 20.0;
                            state.a_rectangle_min_y =
                                other.position_vertical - other.toy.abs() - 82.0 - 20.0;
                            state.a_rectangle_max_x =
                                other.position_horizontal + other.tox.abs() + 10.0 + 20.0;
                            state.a_rectangle_max_y = other.position_vertical + other.toy.abs()
                                - other.sit * state.sitmax
                                + 50.0;
                            if meets_rectangle(state, segment) {
                                return Some(false);
                            }
                        }
                    }
                }
            }
        }
        state.tracer_i4 += 1.0;
    }
    state.tracer_i4 = 0.0;
    while state.tracer_i4 < state.barrelstotal {
        if guarded_barrel_meets(state, world, by, segment)? {
            return Some(false);
        }
        state.tracer_i4 += 1.0;
    }
    Some(true)
}

/// Barrel `tracer_i4` has a teammate of `by` within 150 units, the global
/// `tracer_ok`, is alive and meets the segment.
///
/// Original: block in `$АОlTО1`, game/scripts/frame2.js:19341–19443
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn guarded_barrel_meets(
    state: &mut State,
    world: &World,
    by: f64,
    segment: Segment,
) -> Option<bool> {
    let shooter = world.mens.get(slot(by)?)?;
    let barrel_slot = slot(state.tracer_i4)?;
    state.tracer_ok = false;
    state.tracer_i5 = 0.0;
    while state.tracer_i5 < state.playerstotal && !state.tracer_ok {
        let other = world.mens.get(slot(state.tracer_i5)?)?;
        if other.io {
            if shooter.team == other.team && shooter.team != 0.0 {
                if state.tracer_i5 != shooter.hunt {
                    if by != other.hunt {
                        if !other.dying {
                            let barrel = world.barrels.get(barrel_slot)?;
                            let distance = dist2_d(
                                other.position_horizontal,
                                other.position_vertical,
                                barrel.position_horizontal,
                                barrel.position_vertical,
                            );
                            if distance < 150.0 {
                                state.tracer_ok = true;
                            }
                        }
                    }
                }
            }
        }
        state.tracer_i5 += 1.0;
    }
    if state.tracer_ok {
        let barrel = world.barrels.get(barrel_slot)?;
        if barrel.hea > 0.0 {
            state.a_rectangle_min_x = barrel.position_horizontal - 30.0;
            state.a_rectangle_min_y = barrel.position_vertical - 30.0;
            state.a_rectangle_max_x = barrel.position_horizontal + 30.0;
            state.a_rectangle_max_y = barrel.position_vertical + 30.0;
            return Some(meets_rectangle(state, segment));
        }
    }
    Some(false)
}
