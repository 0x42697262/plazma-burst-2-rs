mod tuning;

use crate::grid::tuning::{FAR_PADDING, LONG_AXIS, MARGIN, MINIMUM_SIDE};
use pb2_js_number::{js_floor, js_sqrt, to_int32};

/// Axis-aligned bounds in world units, increasing rightward and downward.
#[derive(Clone, Copy, Debug)]
pub struct Rectangle {
    /// Left edge.
    pub left: f64,
    /// Upper edge.
    pub top: f64,
    /// Horizontal extent.
    pub width: f64,
    /// Vertical extent.
    pub height: f64,
}

impl Rectangle {
    fn is_valid(self) -> bool {
        self.left.is_finite()
            && self.top.is_finite()
            && self.width > 0.0
            && self.height > 0.0
            && (self.left + self.width).is_finite()
            && (self.top + self.height).is_finite()
    }
}

/// Offline grid geometry, independent of storage for the wall lists.
#[derive(Clone, Copy, Debug)]
pub struct WallGrid {
    left: f64,
    top: f64,
    side: i32,
    columns: i32,
    rows: i32,
}

/// Inclusive cell range for one wall. This does not allocate a dense grid.
#[derive(Clone, Copy, Debug)]
pub struct WallCoverage {
    grid: WallGrid,
    first_column: f64,
    last_column: f64,
    first_row: f64,
    last_row: f64,
}

/// Ceil through the sign-reversed floor identity.
fn ceiling(value: f64) -> f64 {
    -js_floor(-value)
}

fn dimension(minimum: f64, maximum: f64, side: f64) -> Option<i32> {
    let cells = ceiling((maximum - minimum) / side);
    if !(1.0..=f64::from(i32::MAX)).contains(&cells) {
        return None;
    }
    Some(to_int32(cells))
}

impl WallGrid {
    /// Compute offline geometry for a nonempty scene with positive extents.
    /// Reject invalid or unrepresentable dimensions before allocating storage.
    /// Port of game/scripts/frame2.js:11446–11468.
    #[must_use]
    pub fn new(bounds: Rectangle, wall_count: u32) -> Option<Self> {
        if !bounds.is_valid() || wall_count == 0 {
            return None;
        }
        let right = bounds.left + bounds.width;
        let bottom = bounds.top + bounds.height;
        let width = right - bounds.left;
        let height = bottom - bounds.top;
        let longest = width.max(height);
        let preliminary = to_int32(MINIMUM_SIDE.max(longest / LONG_AXIS));
        let density = js_sqrt(width * height / f64::from(wall_count));
        let side = to_int32(f64::from(preliminary).max(density));
        if side <= 0 {
            return None;
        }
        let cell_width = f64::from(side);
        let left = bounds.left - cell_width;
        let top = bounds.top - cell_width;
        let columns = dimension(left, right + cell_width * FAR_PADDING, cell_width)?;
        let rows = dimension(top, bottom + cell_width * FAR_PADDING, cell_width)?;
        Some(Self {
            left,
            top,
            side,
            columns,
            rows,
        })
    }

    /// Offline grid origin from game/scripts/frame2.js:11460–11468 and
    /// `flash/pb2_re34_fla/MainTimeline.as:13015–13033`.
    #[must_use]
    pub fn origin(self) -> (f64, f64) {
        (self.left, self.top)
    }

    /// Cell side in world units, then the number of columns and rows.
    #[must_use]
    pub fn dimensions(self) -> (i32, i32, i32) {
        (self.side, self.columns, self.rows)
    }

    /// Compute the padded cell range for a positive-size static wall.
    /// Port of game/scripts/frame2.js:10299–10344.
    #[must_use]
    pub fn coverage(self, wall: Rectangle) -> Option<WallCoverage> {
        if !wall.is_valid() {
            return None;
        }
        let cell_width = f64::from(self.side);
        Some(WallCoverage {
            grid: self,
            first_column: js_floor((wall.left - MARGIN - self.left) / cell_width),
            first_row: js_floor((wall.top - MARGIN - self.top) / cell_width),
            last_column: ceiling((wall.left + wall.width + MARGIN - self.left) / cell_width),
            last_row: ceiling((wall.top + wall.height + MARGIN - self.top) / cell_width),
        })
    }
}

impl WallCoverage {
    /// Whether the queried cell contains this wall before exact collision checks.
    /// Port of game/scripts/frame2.js:10339–10343,10392–10407.
    #[must_use]
    pub fn contains_candidate(self, horizontal: f64, vertical: f64) -> bool {
        let cell_width = f64::from(self.grid.side);
        let column = js_floor((horizontal - self.grid.left) / cell_width);
        let row = js_floor((vertical - self.grid.top) / cell_width);
        (0.0..f64::from(self.grid.columns)).contains(&column)
            && (0.0..f64::from(self.grid.rows)).contains(&row)
            && (self.first_column..=self.last_column).contains(&column)
            && (self.first_row..=self.last_row).contains(&row)
    }
}

#[cfg(feature = "authored-world")]
impl WallGrid {
    /// Original floor-based cell selection from `game/scripts/frame2.js:36060–36072`
    /// and `flash/pb2_re34_fla/MainTimeline.as:32239–32247`.
    pub(crate) fn cell_index(self, horizontal: f64, vertical: f64) -> Option<usize> {
        let locate = |value: f64, origin: f64, limit: i32| {
            let cell = js_floor((value - origin) / f64::from(self.side));
            if !(0.0..f64::from(limit)).contains(&cell) {
                return None;
            }
            usize::try_from(to_int32(cell)).ok()
        };
        let column = locate(horizontal, self.left, self.columns)?;
        let row = locate(vertical, self.top, self.rows)?;
        column
            .checked_mul(usize::try_from(self.rows).ok()?)?
            .checked_add(row)
    }
}

#[test]
fn dimension_counts_partial_cells_once() {
    assert_eq!(dimension(-100., 100., 100.), Some(2));
    assert_eq!(dimension(-100., 101., 100.), Some(3));
}
