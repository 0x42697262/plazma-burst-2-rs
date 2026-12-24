//! Spatial partition cells and world box queries.

use alloc::vec::Vec;
use pb2_js_number::{js_floor, to_int32};

/// Door fields read by point traces.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Door {
    /// Left edge.
    pub position_horizontal: f64,
    /// Top edge.
    pub position_vertical: f64,
    /// Width, the original `w` property.
    pub width: f64,
    /// Height, the original `h` property.
    pub height: f64,
    /// Horizontal speed.
    pub tox: f64,
    /// Vertical speed.
    pub toy: f64,
    /// Travelling to its target, `moving` (`$1TIeе`).
    pub moving: bool,
}

/// `near_box_bsp[column][row]` where the column is not in the grid, a
/// NaN: `undefined[row]` throws a `TypeError`.
///
/// Original: line of `$о001lO`, game/scripts/frame2.js:10407–10407
pub const NEAR_BOX_COLUMN_LINE: u32 = 10407;

/// Parallel arrays and cell lists used to select nearby world boxes.
#[derive(Debug, Default, Clone)]
pub struct SpatialIndex {
    /// Left edges by box index.
    pub boxx: Vec<f64>,
    /// Top edges by box index.
    pub boxy: Vec<f64>,
    /// Widths by box index.
    pub boxw: Vec<f64>,
    /// Heights by box index.
    pub boxh: Vec<f64>,

    /// Horizontal origin of the lookup grid.
    pub near_box_bsp_left: f64,
    /// Vertical origin of the lookup grid.
    pub near_box_bsp_top: f64,
    /// Side length of a cell in world units.
    pub near_box_bsp_stepsize: f64,
    /// Horizontal cell count from the original state.
    pub near_box_bsp_width: f64,
    /// Vertical cell count from the original state.
    pub near_box_bsp_height: f64,
    /// Box indices, with the column selected before the row.
    pub near_box_bsp: Vec<Vec<Vec<usize>>>,
    /// Shared list returned for positions outside the grid.
    pub near_box_bsp_empty: Vec<usize>,
}

impl SpatialIndex {
    /// Select the column and row containing a world point.
    ///
    /// A NaN coordinate passes every bound test: a NaN column reads
    /// `near_box_bsp[NaN]`, `undefined`, whose row read throws at
    /// [`NEAR_BOX_COLUMN_LINE`] (`None`); a NaN row in a column reads
    /// `undefined`, which this returns as `Some(None)` and on which every
    /// caller throws. An infinity fails a bound test and reads the empty
    /// list.
    ///
    /// Original: `$о001lO`, game/scripts/frame2.js:10348–10408
    /// Flash: `GetNearBoxBSP_at`, `flash/pb2_re34_fla/MainTimeline.as:12139`
    #[must_use]
    pub fn get_near_box_bsp_at(
        &self,
        horizontal: &mut f64,
        vertical: &mut f64,
    ) -> Option<Option<&[usize]>> {
        *horizontal = js_floor((*horizontal - self.near_box_bsp_left) / self.near_box_bsp_stepsize);
        *vertical = js_floor((*vertical - self.near_box_bsp_top) / self.near_box_bsp_stepsize);
        if *horizontal < 0.0 {
            return Some(Some(&self.near_box_bsp_empty));
        }
        if *horizontal >= self.near_box_bsp_width {
            return Some(Some(&self.near_box_bsp_empty));
        }
        if *vertical < 0.0 {
            return Some(Some(&self.near_box_bsp_empty));
        }
        if *vertical >= self.near_box_bsp_height {
            return Some(Some(&self.near_box_bsp_empty));
        }
        if horizontal.is_nan() {
            return None;
        }
        let column = usize::try_from(to_int32(*horizontal)).ok()?;
        let cells = self.near_box_bsp.get(column)?;
        if vertical.is_nan() {
            return Some(None);
        }
        let row = usize::try_from(to_int32(*vertical)).ok()?;
        Some(cells.get(row).map(Vec::as_slice))
    }

    /// The boxes of the cell at a point that a `for…of` or a `.length`
    /// at `line` reads, or the line where the original throws:
    /// [`NEAR_BOX_COLUMN_LINE`] where the column is not in the grid,
    /// `line` where the cell is `undefined`.
    ///
    /// # Errors
    /// The line of the original's `TypeError`.
    pub fn cell_boxes(
        &self,
        horizontal: &mut f64,
        vertical: &mut f64,
        line: u32,
    ) -> Result<&[usize], u32> {
        match self.get_near_box_bsp_at(horizontal, vertical) {
            Some(Some(cell)) => Ok(cell),
            Some(None) => Err(line),
            None => Err(NEAR_BOX_COLUMN_LINE),
        }
    }

    /// Test inclusive box boundaries in cell iteration order.
    ///
    /// Original: `$ТНOМНI`, game/scripts/frame2.js:19636–19647
    /// Flash: `TracePointOnlyBoxes`, `flash/pb2_re34_fla/MainTimeline.as:18146`
    #[expect(
        clippy::collapsible_if,
        reason = "Keep the four original boundary tests separate"
    )]
    pub fn trace_point_only_boxes(
        &self,
        horizontal: f64,
        vertical: f64,
        tracep: &mut usize,
    ) -> Option<bool> {
        let (mut column, mut row) = (horizontal, vertical);
        for &index in self.get_near_box_bsp_at(&mut column, &mut row).flatten()? {
            *tracep = index;
            if horizontal >= *self.boxx.get(index)? {
                if horizontal <= self.boxx.get(index)? + self.boxw.get(index)? {
                    if vertical >= *self.boxy.get(index)? {
                        if vertical <= self.boxy.get(index)? + self.boxh.get(index)? {
                            return Some(false);
                        }
                    }
                }
            }
        }
        Some(true)
    }
}
