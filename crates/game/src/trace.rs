//! Segment crossings and point traces against world boxes and doors.
use crate::atom::{World, element, index_value, slot};
use crate::contact::State;
use crate::physics::math_abs;
use crate::script_value::read;

/// Smaller of two values, preferring the second when they compare unordered
/// or equal, as `(first<second ?first:second)` does.
fn lesser(first: f64, second: f64) -> f64 {
    if first < second {
        first
    } else {
        second
    }
}

/// Larger of two values, preferring the second when they compare unordered
/// or equal, as `(first>second ?first:second)` does.
fn greater(first: f64, second: f64) -> f64 {
    if first > second {
        first
    } else {
        second
    }
}

/// Intersect the segment from the first to the second point with the
/// segment from the third to the fourth point. The line parameter goes to
/// `v` ([`State::vertical_contact`]) and the crossing to `retux` and `retuy`.
/// Both segments are widened by one unit in each axis.
///
/// Original: `$AOIoTO`, game/scripts/frame2.js:19551–19569
/// Flash: `CheckCrossSimple`, `flash/pb2_re34_fla/MainTimeline.as:18002`
///
/// # Quirk
/// The final `return false` follows a nested chain whose innermost body is
/// `return true`; there is no other path to `true`.
pub fn check_cross_simple(
    state: &mut State,
    first_horizontal: f64,
    first_vertical: f64,
    second_horizontal: f64,
    second_vertical: f64,
    third_horizontal: f64,
    third_vertical: f64,
    fourth_horizontal: f64,
    fourth_vertical: f64,
) -> bool {
    cross_segments(
        state,
        [
            first_horizontal,
            first_vertical,
            second_horizontal,
            second_vertical,
        ],
        [
            third_horizontal,
            third_vertical,
            fourth_horizontal,
            fourth_vertical,
        ],
    )
}

/// [`check_cross_simple`] with a ninth parameter the body never reads; the
/// two bodies are the same statements.
///
/// Original: `$TОpе0р`, game/scripts/frame2.js:19505–19550
/// Flash: `CheckCross`, `flash/pb2_re34_fla/MainTimeline.as:17943`
pub fn check_cross(
    state: &mut State,
    first_horizontal: f64,
    first_vertical: f64,
    second_horizontal: f64,
    second_vertical: f64,
    third_horizontal: f64,
    third_vertical: f64,
    fourth_horizontal: f64,
    fourth_vertical: f64,
    _unused: f64,
) -> bool {
    cross_segments(
        state,
        [
            first_horizontal,
            first_vertical,
            second_horizontal,
            second_vertical,
        ],
        [
            third_horizontal,
            third_vertical,
            fourth_horizontal,
            fourth_vertical,
        ],
    )
}

/// The body shared by [`check_cross`] and [`check_cross_simple`]; each
/// segment is horizontal and vertical of its first end, then of its second.
///
/// Original: body of `$AOIoTO`, game/scripts/frame2.js:19553–19568
#[expect(
    clippy::collapsible_if,
    reason = "Keep the eight original nested boundary tests"
)]
fn cross_segments(state: &mut State, first: [f64; 4], second: [f64; 4]) -> bool {
    let [
        first_horizontal,
        first_vertical,
        second_horizontal,
        second_vertical,
    ] = first;
    let [
        third_horizontal,
        third_vertical,
        fourth_horizontal,
        fourth_vertical,
    ] = second;
    state.vertical_contact = ((first_horizontal - second_horizontal)
        * (third_vertical - second_vertical)
        + (first_vertical - second_vertical) * (second_horizontal - third_horizontal))
        / ((first_vertical - second_vertical) * (fourth_horizontal - third_horizontal)
            - (first_horizontal - second_horizontal) * (fourth_vertical - third_vertical));
    state.retux =
        third_horizontal + (fourth_horizontal - third_horizontal) * state.vertical_contact;
    state.retuy = third_vertical + (fourth_vertical - third_vertical) * state.vertical_contact;
    if lesser(second_horizontal, first_horizontal) - 1.0 <= state.retux {
        if greater(second_horizontal, first_horizontal) + 1.0 >= state.retux {
            if lesser(second_vertical, first_vertical) - 1.0 <= state.retuy {
                if greater(second_vertical, first_vertical) + 1.0 >= state.retuy {
                    if lesser(third_horizontal, fourth_horizontal) - 1.0 <= state.retux {
                        if greater(third_horizontal, fourth_horizontal) + 1.0 >= state.retux {
                            if lesser(third_vertical, fourth_vertical) - 1.0 <= state.retuy {
                                if greater(third_vertical, fourth_vertical) + 1.0 >= state.retuy {
                                    return true;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    false
}

/// [`check_cross_simple`] after a test of the two segments' bounding
/// boxes: segments whose boxes do not overlap return `false` and leave
/// `v`, `retux` and `retuy` unchanged.
///
/// Original: `$oе1AеН`, game/scripts/frame2.js:19570–19602
#[expect(
    clippy::collapsible_if,
    reason = "Keep the four original bounding box tests separate"
)]
pub fn check_cross_simple_opti(state: &mut State, first: [f64; 4], second: [f64; 4]) -> bool {
    let [
        first_horizontal,
        first_vertical,
        second_horizontal,
        second_vertical,
    ] = first;
    let [
        third_horizontal,
        third_vertical,
        fourth_horizontal,
        fourth_vertical,
    ] = second;
    if greater(first_horizontal, second_horizontal) >= lesser(third_horizontal, fourth_horizontal) {
        if lesser(first_horizontal, second_horizontal)
            <= greater(third_horizontal, fourth_horizontal)
        {
            if greater(first_vertical, second_vertical) >= lesser(third_vertical, fourth_vertical) {
                if lesser(first_vertical, second_vertical)
                    <= greater(third_vertical, fourth_vertical)
                {
                    return cross_segments(state, first, second);
                }
            }
        }
    }
    false
}

/// `for(i2 of get_near_box_bsp_at(x,y))` of `TracePoint`, which throws
/// on an `undefined` cell.
///
/// Original: loop in `$рeHТрT`, game/scripts/frame2.js:19606–19606
const POINT_CELL_LINE: u32 = 19606;

/// `for(i3 of get_near_box_bsp_at(x,y))` of `TracePointNoRagdolls`,
/// which throws on an `undefined` cell.
///
/// Original: loop in `$0oеcН`, game/scripts/frame2.js:19663–19663
const NO_RAGDOLLS_CELL_LINE: u32 = 19663;

/// Whether a point lies outside every nearby world box and every door,
/// with inclusive edges. The loop variable is the global `i3`.
/// Missing geometry returns `None`.
///
/// Original: `$0oеcН`, game/scripts/frame2.js:19660–19678
/// Flash: `TracePointNoRagdolls`, `flash/pb2_re34_fla/MainTimeline.as:18167`
#[expect(
    clippy::collapsible_if,
    reason = "Keep the four original boundary tests separate"
)]
pub fn trace_point_no_ragdolls(state: &mut State, horizontal: f64, vertical: f64) -> Option<bool> {
    let (mut column, mut row) = (horizontal, vertical);
    let cell = match state
        .spatial
        .cell_boxes(&mut column, &mut row, NO_RAGDOLLS_CELL_LINE)
    {
        Ok(cell) => cell,
        Err(line) => return crate::thrown::throw(state, crate::thrown::FRAME_SCRIPT, line),
    };
    for &index in cell {
        state.i3 = index_value(index)?;
        let current = slot(state.i3)?;
        if horizontal >= *state.spatial.boxx.get(current)? {
            if horizontal <= state.spatial.boxx.get(current)? + state.spatial.boxw.get(current)? {
                if vertical >= *state.spatial.boxy.get(current)? {
                    if vertical
                        <= state.spatial.boxy.get(current)? + state.spatial.boxh.get(current)?
                    {
                        return Some(false);
                    }
                }
            }
        }
    }
    state.i3 = 0.0;
    while state.i3 < state.doorstotal {
        let door = state.doors.get(slot(state.i3)?)?;
        if horizontal >= door.position_horizontal {
            if horizontal <= door.position_horizontal + door.width {
                if vertical >= door.position_vertical {
                    if vertical <= door.position_vertical + door.height {
                        return Some(false);
                    }
                }
            }
        }
        state.i3 += 1.0;
    }
    Some(true)
}

/// Whether a point lies outside every nearby world box, every door and,
/// with atom collisions on, every awake or sleeping atom larger than 5
/// units. The global `i2` is the loop variable: the box loop leaves it at
/// the last box id it visited.
///
/// Original: `$рeHТрT`, game/scripts/frame2.js:19603–19634
/// Flash: `TracePoint`, `flash/pb2_re34_fla/MainTimeline.as:18080`
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original boundary tests separate"
)]
pub fn trace_point(
    state: &mut State,
    world: &World,
    horizontal: f64,
    vertical: f64,
) -> Option<bool> {
    let (mut column, mut row) = (horizontal, vertical);
    let cell = match state
        .spatial
        .cell_boxes(&mut column, &mut row, POINT_CELL_LINE)
    {
        Ok(cell) => cell,
        Err(line) => return crate::thrown::throw(state, crate::thrown::FRAME_SCRIPT, line),
    };
    for &index in cell {
        state.i2 = index_value(index)?;
        if horizontal >= *state.spatial.boxx.get(index)? {
            if horizontal <= state.spatial.boxx.get(index)? + state.spatial.boxw.get(index)? {
                if vertical >= *state.spatial.boxy.get(index)? {
                    if vertical <= state.spatial.boxy.get(index)? + state.spatial.boxh.get(index)? {
                        return Some(false);
                    }
                }
            }
        }
    }
    state.i2 = 0.0;
    while state.i2 < state.doorstotal {
        let door = state.doors.get(slot(state.i2)?)?;
        if horizontal >= door.position_horizontal {
            if horizontal <= door.position_horizontal + door.width {
                if vertical >= door.position_vertical {
                    if vertical <= door.position_vertical + door.height {
                        return Some(false);
                    }
                }
            }
        }
        state.i2 += 1.0;
    }
    if state.ragdoll_collide {
        state.i2 = 0.0;
        while state.i2 < state.atotal {
            if is_solid_atom_at(state, world, horizontal, vertical)? {
                return Some(false);
            }
            state.i2 += 1.0;
        }
    }
    Some(true)
}

/// Atom `i2` is larger than 5 units, awake or asleep, and its square
/// holds the point, edges excluded.
///
/// Original: block in `$рeHТрT`, game/scripts/frame2.js:19624–19630
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn is_solid_atom_at(state: &State, world: &World, horizontal: f64, vertical: f64) -> Option<bool> {
    let atoms = &world.atoms;
    let atom = state.i2;
    if element(&atoms.arad, atom).unwrap_or(crate::script_value::UNDEFINED_NUMBER) > 5.0 {
        let life = read(&atoms.aio, atom);
        if life.loosely_equals_boolean(true) || life.loosely_equals_boolean(false) {
            let radius = element(&atoms.arad, atom)?;
            if horizontal > element(&atoms.ax, atom)? - radius {
                if horizontal < element(&atoms.ax, atom)? + radius {
                    if vertical > element(&atoms.ay, atom)? - radius {
                        if vertical < element(&atoms.ay, atom)? + radius {
                            return Some(true);
                        }
                    }
                }
            }
        }
    }
    Some(false)
}

/// Rectangles at most this wide or high are skipped by
/// [`trace_line_f_nopushers`] when asked to.
///
/// Original: `$pTcАер`, game/scripts/frame2.js:18934–18934
const THIN_RECTANGLE_LIMIT: f64 = 60.0 * 1.0 * 0.816;

/// Smallest horizontal extent for which the segment is treated as a line
/// of finite slope.
///
/// Original: literal in `$0АO0o`, game/scripts/frame2.js:19005–19005
const VERTICAL_SEGMENT_LIMIT: f64 = 0.000_000_1;

/// Whether the segment between two points misses every world box and
/// door, clipping it against each rectangle. Thin rectangles are ignored
/// with [`ThinRectangles::Skip`]. `None` where geometry is missing.
///
/// Original: `$0АO0o`, game/scripts/frame2.js:18935–19040
/// Flash: `TraceLineF_nopushers`, `flash/pb2_re34_fla/MainTimeline.as:17399`
#[expect(
    clippy::collapsible_if,
    clippy::neg_cmp_op_on_partial_ord,
    reason = "Keep the original nested tests and the loop test that NaN ends"
)]
pub fn trace_line_f_nopushers(
    state: &mut State,
    first_horizontal: f64,
    first_vertical: f64,
    second_horizontal: f64,
    second_vertical: f64,
    thin: ThinRectangles,
) -> Option<bool> {
    state.tracer_i4 = 0.0;
    let mut is_first_pass = true;
    loop {
        if !is_first_pass {
            state.tracer_i4 += 1.0;
        }
        is_first_pass = false;
        if !(state.tracer_i4 < state.boxestotal + state.doorstotal) {
            break;
        }
        if state.tracer_i4 < state.boxestotal {
            let current = slot(state.tracer_i4)?;
            let spatial = &state.spatial;
            state.a_rectangle_min_x = *spatial.boxx.get(current)?;
            state.a_rectangle_min_y = *spatial.boxy.get(current)?;
            state.a_rectangle_max_x = spatial.boxx.get(current)? + spatial.boxw.get(current)?;
            state.a_rectangle_max_y = spatial.boxy.get(current)? + spatial.boxh.get(current)?;
        } else {
            let door = state.doors.get(slot(state.tracer_i4 - state.boxestotal)?)?;
            state.a_rectangle_min_x = door.position_horizontal;
            state.a_rectangle_min_y = door.position_vertical;
            state.a_rectangle_max_x = door.position_horizontal + door.width;
            state.a_rectangle_max_y = door.position_vertical + door.height;
        }
        if first_horizontal < state.a_rectangle_min_x {
            if second_horizontal < state.a_rectangle_min_x {
                continue;
            }
        }
        if first_horizontal > state.a_rectangle_max_x {
            if second_horizontal > state.a_rectangle_max_x {
                continue;
            }
        }
        if first_vertical < state.a_rectangle_min_y {
            if second_vertical < state.a_rectangle_min_y {
                continue;
            }
        }
        if first_vertical > state.a_rectangle_max_y {
            if second_vertical > state.a_rectangle_max_y {
                continue;
            }
        }
        if thin == ThinRectangles::Skip {
            if state.a_rectangle_max_x - state.a_rectangle_min_x <= THIN_RECTANGLE_LIMIT
                || state.a_rectangle_max_y - state.a_rectangle_min_y <= THIN_RECTANGLE_LIMIT
            {
                continue;
            }
        }
        if first_horizontal > second_horizontal {
            state.min_x = second_horizontal;
            state.max_x = first_horizontal;
        } else {
            state.min_x = first_horizontal;
            state.max_x = second_horizontal;
        }
        if state.max_x > state.a_rectangle_max_x {
            state.max_x = state.a_rectangle_max_x;
        }
        if state.min_x < state.a_rectangle_min_x {
            state.min_x = state.a_rectangle_min_x;
        }
        state.min_y = first_vertical;
        state.max_y = second_vertical;
        state.dx = second_horizontal - first_horizontal;
        if math_abs(state.dx) > VERTICAL_SEGMENT_LIMIT {
            state.slope = (second_vertical - first_vertical) / state.dx;
            state.intercept = first_vertical - state.slope * first_horizontal;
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
        if state.min_x <= state.max_x {
            if state.min_y <= state.max_y {
                return Some(false);
            }
        }
    }
    Some(true)
}

/// The fifth parameter of `TraceLineF_nopushers`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinRectangles {
    /// `false`, the default: test every rectangle.
    Test,
    /// `true`: skip rectangles thinner than [`THIN_RECTANGLE_LIMIT`].
    Skip,
}
