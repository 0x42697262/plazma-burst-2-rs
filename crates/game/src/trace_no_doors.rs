//! `trace_line_no_doors`: whether a segment misses every box, with the
//! trace globals of the original as scratch values.
use crate::atom::element;
use crate::contact::State;
use crate::physics::math_abs;

/// Smallest horizontal extent for which the segment's slope is used.
///
/// Original: literal in `$OM1МеА`, game/scripts/frame2.js:19206–19206
const VERTICAL_EPSILON: f64 = 0.000_000_1;

/// `true` when the segment from (`from_horizontal`, `from_vertical`) to
/// (`to_horizontal`, `to_vertical`) crosses no box; doors are not
/// tested. The loop variable `tracer_i4`, the box bounds, the clipped
/// segment and the globals `dx`, `a`, `b` and `tmp2` keep the values the
/// original leaves in them. `None` where a box index reads `undefined`.
///
/// Original: `$OM1МеА`, game/scripts/frame2.js:19154–19241
/// Flash: `TraceLine_no_doors`, `flash/pb2_re34_fla/MainTimeline.as:17606`
#[must_use]
pub fn trace_line_no_doors(
    state: &mut State,
    from_horizontal: f64,
    from_vertical: f64,
    to_horizontal: f64,
    to_vertical: f64,
) -> Option<bool> {
    state.tracer_i4 = 0.0;
    while state.tracer_i4 < state.boxestotal {
        let index = state.tracer_i4;
        let spatial = &state.spatial;
        let left = element(&spatial.boxx, index)?;
        let top = element(&spatial.boxy, index)?;
        let width = element(&spatial.boxw, index)?;
        let height = element(&spatial.boxh, index)?;
        state.a_rectangle_min_x = left;
        if from_horizontal < state.a_rectangle_min_x && to_horizontal < state.a_rectangle_min_x {
            state.tracer_i4 += 1.0;
            continue;
        }
        state.a_rectangle_max_x = left + width;
        if from_horizontal > state.a_rectangle_max_x && to_horizontal > state.a_rectangle_max_x {
            state.tracer_i4 += 1.0;
            continue;
        }
        state.a_rectangle_min_y = top;
        if from_vertical < state.a_rectangle_min_y && to_vertical < state.a_rectangle_min_y {
            state.tracer_i4 += 1.0;
            continue;
        }
        state.a_rectangle_max_y = top + height;
        if from_vertical > state.a_rectangle_max_y && to_vertical > state.a_rectangle_max_y {
            state.tracer_i4 += 1.0;
            continue;
        }
        if from_horizontal > to_horizontal {
            state.min_x = to_horizontal;
            state.max_x = from_horizontal;
        } else {
            state.min_x = from_horizontal;
            state.max_x = to_horizontal;
        }
        if state.max_x > state.a_rectangle_max_x {
            state.max_x = state.a_rectangle_max_x;
        }
        if state.min_x < state.a_rectangle_min_x {
            state.min_x = state.a_rectangle_min_x;
        }
        state.min_y = from_vertical;
        state.max_y = to_vertical;
        state.dx = to_horizontal - from_horizontal;
        if math_abs(state.dx) > VERTICAL_EPSILON {
            state.slope = (to_vertical - from_vertical) / state.dx;
            state.intercept = from_vertical - state.slope * from_horizontal;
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
        if state.min_x <= state.max_x && state.min_y <= state.max_y {
            return Some(false);
        }
        state.tracer_i4 += 1.0;
    }
    Some(true)
}
