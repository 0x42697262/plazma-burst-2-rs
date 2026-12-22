//! The box grid `near_box_bsp`: its cell size, its bounds with a margin,
//! and its empty cells.
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::Level;
use crate::map_load::prologue::check_deadline;
use alloc::vec::Vec;
use pb2_js_number::{js_ceil, js_sqrt, to_int32};

/// Smallest cell size, and the share of the larger side of the boxes'
/// bounds a cell takes.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:11446–11446
const CELL: (f64, f64) = (100.0, 64.0);

/// Cells of margin around the boxes in multiplayer and in single player.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:11460–11460
const MARGIN_CELLS: (f64, f64) = (3.0, 1.0);

/// `~~value`: `ToInt32` as a number.
fn truncate(value: f64) -> f64 {
    f64::from(to_int32(value))
}

/// `Math.max(first, second)`.
fn math_max(first: f64, second: f64) -> f64 {
    crate::contact::js_max(first, second)
}

/// Largest grid side this crate allocates.
const LARGEST_SIDE: f64 = 16_777_216.0;

/// Exclusive bound of an array length, 2³².
const LENGTH_BOUND: f64 = 4_294_967_296.0;

/// `array.length = value`: a value that is not an integer from 0 to
/// 2³² − 1 throws a `RangeError`.
fn array_length(value: f64, line: u32) -> Result<usize, LoadError> {
    let is_whole = pb2_js_number::js_floor(value).to_bits() == value.to_bits();
    let is_length = (0.0..LENGTH_BOUND).contains(&value) && is_whole;
    if !is_length {
        return Err(LoadError::Thrown(line));
    }
    if value > LARGEST_SIDE {
        return Err(LoadError::Unrepresentable(line));
    }
    let whole = u32::try_from(to_int32(value)).map_err(|_| LoadError::Unrepresentable(line))?;
    usize::try_from(whole).map_err(|_| LoadError::Unrepresentable(line))
}

/// The cell size, the margin, the cell counts and the empty cells; the
/// loop variables are the function's `i` and the global `i2`.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11446–11500
pub(crate) fn size_grid(
    state: &mut State,
    level: &mut Level,
    deadline: f64,
    date_now: &mut dyn FnMut() -> f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let spatial = &mut state.spatial;
    let span = math_max(
        level.near_box_bsp_right - spatial.near_box_bsp_left,
        level.near_box_bsp_bottom - spatial.near_box_bsp_top,
    );
    spatial.near_box_bsp_stepsize = truncate(math_max(CELL.0, span / CELL.1));
    let area = (level.near_box_bsp_right - spatial.near_box_bsp_left)
        * (level.near_box_bsp_bottom - spatial.near_box_bsp_top);
    spatial.near_box_bsp_stepsize = truncate(math_max(
        spatial.near_box_bsp_stepsize,
        js_sqrt(area / state.boxestotal),
    ));
    let margin = if state.mp_mode {
        MARGIN_CELLS.0
    } else {
        MARGIN_CELLS.1
    };
    let step = spatial.near_box_bsp_stepsize;
    spatial.near_box_bsp_left -= step * margin;
    level.near_box_bsp_right += step * 2.0 * margin;
    spatial.near_box_bsp_top -= step * margin;
    level.near_box_bsp_bottom += step * 2.0 * margin;
    spatial.near_box_bsp_width =
        js_ceil((level.near_box_bsp_right - spatial.near_box_bsp_left) / step);
    spatial.near_box_bsp_height =
        js_ceil((level.near_box_bsp_bottom - spatial.near_box_bsp_top) / step);
    let width = array_length(spatial.near_box_bsp_width, 11470)?;
    spatial.near_box_bsp = Vec::new();
    spatial.near_box_bsp.resize(width, Vec::new());
    let height = spatial.near_box_bsp_height;
    let mut column = 0.0;
    while column < state.spatial.near_box_bsp_width {
        check_deadline(state, deadline, date_now, events)?;
        let rows = array_length(height, 11478)?;
        let cells = state
            .spatial
            .near_box_bsp
            .get_mut(crate::atom::slot(column).ok_or(LoadError::Unrepresentable(11478))?)
            .ok_or(LoadError::Unrepresentable(11478))?;
        *cells = Vec::new();
        cells.resize(rows, Vec::new());
        state.i2 = 0.0;
        while state.i2 < height {
            check_deadline(state, deadline, date_now, events)?;
            state.i2 += 1.0;
        }
        column += 1.0;
    }
    level.grid_made = true;
    Ok(())
}
