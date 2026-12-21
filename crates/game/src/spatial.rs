//! Spatial partition cells and world box queries.

use alloc::vec::Vec;
use pb2_js_number::{js_floor, to_int32};

/// Parallel arrays and cell lists used to select nearby world boxes.
#[derive(Debug, Default)]
pub struct SpatialIndex {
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
    /// Original: `$о001lO`, game/scripts/frame2.js:10348–10408
    /// Flash: `GetNearBoxBSP_at`, `flash/pb2_re34_fla/MainTimeline.as:12139`
    #[must_use]
    pub fn get_near_box_bsp_at(
        &self,
        horizontal: &mut f64,
        vertical: &mut f64,
    ) -> Option<&[usize]> {
        *horizontal = js_floor((*horizontal - self.near_box_bsp_left) / self.near_box_bsp_stepsize);
        *vertical = js_floor((*vertical - self.near_box_bsp_top) / self.near_box_bsp_stepsize);
        if *horizontal < 0.0 {
            return Some(&self.near_box_bsp_empty);
        }
        if *horizontal >= self.near_box_bsp_width {
            return Some(&self.near_box_bsp_empty);
        }
        if *vertical < 0.0 {
            return Some(&self.near_box_bsp_empty);
        }
        if *vertical >= self.near_box_bsp_height {
            return Some(&self.near_box_bsp_empty);
        }
        let column = usize::try_from(to_int32(*horizontal)).ok()?;
        let row = usize::try_from(to_int32(*vertical)).ok()?;
        self.near_box_bsp.get(column)?.get(row).map(Vec::as_slice)
    }
}
