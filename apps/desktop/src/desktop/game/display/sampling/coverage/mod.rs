//! The share of each pixel a smoothed quadrilateral covers, as the pinned
//! browser's canvas (Skia's analytic antialiasing, `SkScan_AAAPath`, with
//! its analytic edges, `SkAnalyticEdge`, its edge builder and line
//! clipper) computes it for a drawn image whose rectangle the transform
//! turns, or a rectangle smaller than a pixel: the corners are snapped to
//! quarters of a pixel in 16.16 fixed point, the edges sorted, and a
//! convex outline walked row by row, each row's trapezoids turned into
//! alphas of 8 bits. A small outline (32 pixels wide at most, 1024
//! alphas) accumulates in a mask, where a single pixel of a whole row is
//! written rather than added; a larger one goes to the canvas row by row,
//! the partial rows added in a buffer whose flush snaps them (below 8 to
//! none, above 247 to full), the whole rows written.
//!
//! Measured with `tools/oracle/fraction-draw.ts` (squares turned by 30
//! and by 3.6 degrees, one mirrored): `the_transformed_draws_match_the_browsers`.
pub(crate) mod clipper;
pub(crate) mod curves;
pub(crate) mod walk;

use crate::desktop::game::display::sampling::coverage::clipper::clip_segment;
use crate::desktop::game::display::sampling::coverage::curves::{
    Curve, chop_cubic_at_y_extrema, chop_quadratic_at_y_extrema,
};
use crate::desktop::game::display::sampling::coverage::walk::{EdgeList, walk_edges};
use num_traits::ToPrimitive;

/// `SK_Fixed1`, one in 16.16 fixed point.
const FIXED_ONE: i32 = 1 << 16;

/// `SK_MaxS32`.
const MAX_S32: i32 = i32::MAX;

/// `SK_MinS32`.
const MIN_S32: i32 = -i32::MAX;

/// `kDefaultAccuracy`: corners snap to quarters of a pixel.
const ACCURACY: i32 = 2;

/// The size of the table of inverses, `SK_FDot6One * 16`.
const INVERSE_TABLE_SIZE: i32 = 1024;

/// `1 << 22`, the numerator of the table of inverses.
const INVERSE_NUMERATOR: i32 = 1 << 22;

/// `kMinBits` of `quick_div`.
const QUICK_DIVISOR_BITS: i32 = 3;

/// `kMaxAbsA` of `quick_div`, `1 << (31 - (22 - 3))`.
const QUICK_DIVIDEND_LIMIT: i32 = 1 << (31 - (22 - QUICK_DIVISOR_BITS));

/// The widest outline the mask holds.
const MASK_WIDTH: i32 = 32;

/// The most alphas the mask holds.
const MASK_STORAGE: i64 = 1024;

/// A full alpha.
const FULL_ALPHA: u8 = 0xFF;

/// `kSnapDigit`, a sixteenth of a pixel.
const SNAP_DIGIT: i32 = FIXED_ONE >> 4;

/// The fat rectangle's alphas: below 8 is none, above 247 full.
const FAT_ALPHA_LIMITS: (u8, u8) = (8, 247);

/// `snapAlpha` of the run blitter's flush: an added alpha below 8 is
/// none, above 247 full.
const RUN_ALPHA_LIMITS: (u8, u8) = (8, 247);

/// One edge of the outline in 16.16 fixed point (`SkAnalyticEdge`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Edge {
    /// `fX`.
    current_x: i32,
    /// `fDX`.
    dx: i32,
    /// `fUpperX`.
    upper_x: i32,
    /// `fY`.
    current_y: i32,
    /// `fUpperY`.
    upper_y: i32,
    /// `fLowerY`.
    lower_y: i32,
    /// `fDY`.
    dy: i32,
    /// `fWinding`, 1 or -1.
    winding: i8,
    /// The steps of a curve edge (`fEdgeType`, `fCurveCount` and the
    /// forward differences).
    curve: Curve,
}

/// `Sk64_pin_to_s32`.
fn pin(value: i64) -> i32 {
    i32::try_from(value.clamp(i64::from(MIN_S32), i64::from(MAX_S32))).unwrap_or(MAX_S32)
}

/// `Sk32_sat_add`.
fn saturating_add(first: i32, second: i32) -> i32 {
    pin(i64::from(first) + i64::from(second))
}

/// `SkFixedMul`.
pub(crate) fn fixed_multiply(first: i32, second: i32) -> i32 {
    i32::try_from((i64::from(first) * i64::from(second)) >> 16).unwrap_or(0)
}

/// `SkFixedCeilToInt`.
const fn ceil_to_int(value: i32) -> i32 {
    value.wrapping_add(FIXED_ONE - 1) >> 16
}

/// `SkFixedFloorToInt`.
const fn floor_to_int(value: i32) -> i32 {
    value >> 16
}

/// `SkFixedCeilToFixed`.
const fn ceil_to_fixed(value: i32) -> i32 {
    value.wrapping_add(FIXED_ONE - 1) & !0xFFFF
}

/// `SkFixedFloorToFixed`.
const fn floor_to_fixed(value: i32) -> i32 {
    value & !0xFFFF
}

/// `SkIntToFixed`.
const fn int_to_fixed(value: i32) -> i32 {
    value.wrapping_shl(16)
}

/// `quick_inverse`: `1/x` of a 26.6 value in 16.16, from the table of
/// `-(1<<22)/n`.
fn quick_inverse(value: i32) -> i32 {
    if value == 0 {
        return 0;
    }
    INVERSE_NUMERATOR / value
}

/// `SkFDot6Div`.
pub(crate) fn dot6_divide(dividend: i32, divisor: i32) -> i32 {
    if i16::try_from(dividend).is_ok() {
        dividend.wrapping_shl(16) / divisor
    } else {
        pin((i64::from(dividend) << 16) / i64::from(divisor))
    }
}

/// `quick_div`.
pub(crate) fn quick_divide(dividend: i32, divisor: i32) -> i32 {
    let (absolute_dividend, absolute_divisor) = (dividend.abs(), divisor.abs());
    if ((1 << QUICK_DIVISOR_BITS)..INVERSE_TABLE_SIZE).contains(&absolute_divisor)
        && absolute_dividend < QUICK_DIVIDEND_LIMIT
    {
        return dividend.wrapping_mul(quick_inverse(divisor)) >> 6;
    }
    dot6_divide(dividend, divisor)
}

/// `fDY` of `setLine`: `abs(1/fDX)`, the largest value for a vertical
/// or flat edge.
pub(crate) fn inverse_slope((width, height): (i32, i32), slope: i32, absolute_slope: i32) -> i32 {
    if width == 0 || slope == 0 {
        return MAX_S32;
    }
    if absolute_slope < INVERSE_TABLE_SIZE {
        return quick_inverse(absolute_slope);
    }
    quick_divide(height, width).abs()
}

/// `SnapY`: a 16.16 value to the nearest quarter.
pub(crate) fn snap_y(value: i32) -> i32 {
    let unsigned = u32::from_ne_bytes(value.to_ne_bytes());
    let snapped = (unsigned.wrapping_add((1_u32 << 16) >> (ACCURACY + 1)) >> (16 - ACCURACY))
        << (16 - ACCURACY);
    i32::from_ne_bytes(snapped.to_ne_bytes())
}

/// `SkScalarToFDot6(value * 4)`, then to 16.16 and down by the accuracy.
fn to_fixed(value: f32) -> Option<i32> {
    let dot6 = (value * 4.0 * 64.0).trunc().to_i32()?;
    Some(dot6.wrapping_shl(10) >> ACCURACY)
}

impl Edge {
    /// `setLine`: the edge from `start` to `end`, `None` for one of no
    /// height.
    fn line(start: (f32, f32), end: (f32, f32)) -> Option<Self> {
        let mut first = (to_fixed(start.0)?, snap_y(to_fixed(start.1)?));
        let mut second = (to_fixed(end.0)?, snap_y(to_fixed(end.1)?));
        let mut winding = 1;
        if first.1 > second.1 {
            std::mem::swap(&mut first, &mut second);
            winding = -1;
        }
        let height = (second.1 - first.1) >> 10;
        if height == 0 {
            return None;
        }
        let width = (second.0 - first.0) >> 10;
        let slope = quick_divide(width, height);
        let absolute_slope = slope.abs();
        let dy = inverse_slope((width, height), slope, absolute_slope);
        Some(Self {
            current_x: first.0,
            dx: slope,
            upper_x: first.0,
            current_y: first.1,
            upper_y: first.1,
            lower_y: second.1,
            dy,
            winding,
            curve: Curve::Line,
        })
    }

    /// `goY`: the edge's `x` at `y`.
    fn go_y(&mut self, target: i32) {
        if target == self.current_y.wrapping_add(FIXED_ONE) {
            self.current_x = saturating_add(self.current_x, self.dx);
            self.current_y = target;
        } else if target != self.current_y {
            self.current_x = pin(i64::from(self.upper_x)
                + ((i64::from(self.dx) * (i64::from(target) - i64::from(self.upper_y))) >> 16));
            self.current_y = target;
        }
    }

    /// The sentinel after the last edge.
    const fn tail() -> Self {
        Self {
            current_x: MAX_S32,
            dx: 0,
            upper_x: MAX_S32,
            current_y: MAX_S32,
            upper_y: MAX_S32,
            lower_y: MAX_S32,
            dy: MAX_S32,
            winding: 1,
            curve: Curve::Line,
        }
    }
}

/// `SkAnalyticEdgeBuilder::combineVertical`: whether the vertical `edge`
/// joins `last`, or cancels it where the outline is not convex
/// (`fCanCullToTheRight`).
fn combine_vertical(edge: &Edge, last: &mut Edge, shape: Shape) -> Combine {
    let nearly = |first: i32, second: i32| (first - second).abs() < 0x100;
    if !last.is_line() || last.dx != 0 || edge.current_x != last.current_x {
        return Combine::No;
    }
    if edge.winding == last.winding {
        if edge.lower_y == last.upper_y {
            last.upper_y = edge.upper_y;
            last.current_y = last.upper_y;
            return Combine::Partial;
        }
        if nearly(edge.upper_y, last.lower_y) {
            last.lower_y = edge.lower_y;
            return Combine::Partial;
        }
        return Combine::No;
    }
    if shape == Shape::Convex {
        return Combine::No;
    }
    if nearly(edge.upper_y, last.upper_y) {
        if nearly(edge.lower_y, last.lower_y) {
            return Combine::Total;
        }
        if edge.lower_y < last.lower_y {
            last.upper_y = edge.lower_y;
            last.current_y = last.upper_y;
            return Combine::Partial;
        }
        last.upper_y = last.lower_y;
        last.current_y = last.upper_y;
        last.lower_y = edge.lower_y;
        last.winding = edge.winding;
        return Combine::Partial;
    }
    if nearly(edge.lower_y, last.lower_y) {
        if edge.upper_y > last.upper_y {
            last.lower_y = edge.upper_y;
            return Combine::Partial;
        }
        last.lower_y = last.upper_y;
        last.upper_y = edge.upper_y;
        last.current_y = last.upper_y;
        last.winding = edge.winding;
        return Combine::Partial;
    }
    Combine::No
}

/// Whether a path is known to be convex (`isKnownToBeConvex`), which
/// picks the walk of its edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    /// One convex contour: `aaa_walk_convex_edges`.
    Convex,
    /// Any other: `aaa_walk_edges` with the nonzero winding rule.
    Concave,
}

/// What `combineVertical` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Combine {
    /// Nothing.
    No,
    /// The edge joined the last.
    Partial,
    /// The edge and the last cancel: the last is dropped.
    Total,
}

/// `SkAnalyticEdgeBuilder::addLine`.
fn add_line(edges: &mut Vec<Edge>, (start, end): ((f32, f32), (f32, f32)), shape: Shape) {
    let Some(edge) = Edge::line(start, end) else {
        return;
    };
    let combine = match edges.last_mut() {
        Some(last) if edge.dx == 0 => combine_vertical(&edge, last, shape),
        Some(_) | None => Combine::No,
    };
    match combine {
        Combine::No => edges.push(edge),
        Combine::Partial => {}
        Combine::Total => {
            edges.pop();
        }
    }
}

/// Whether both coordinates are finite (`SkIsFinite`).
fn is_finite_point(point: (f32, f32)) -> bool {
    point.0.is_finite() && point.1.is_finite()
}

/// `sect_with_horizontal`.
fn intersect_horizontal(start: (f32, f32), end: (f32, f32), level: f32) -> f32 {
    let height = end.1 - start.1;
    if height.abs() <= NEARLY_ZERO {
        return start.0.midpoint(end.0);
    }
    let (first_x, first_y, second_x, second_y) = (
        f64::from(start.0),
        f64::from(start.1),
        f64::from(end.0),
        f64::from(end.1),
    );
    let result =
        first_x + (f64::from(level) - first_y) * (second_x - first_x) / (second_y - first_y);
    let (low, high) = (first_x.min(second_x), first_x.max(second_x));
    result.clamp(low, high).to_f32().unwrap_or(f32::NAN)
}

/// `SK_ScalarNearlyZero`, `1/(1<<12)`.
const NEARLY_ZERO: f32 = 1.0 / 4096.0;

/// `sect_clamp_with_vertical`.
fn intersect_vertical(start: (f32, f32), end: (f32, f32), level: f32) -> f32 {
    let width = end.0 - start.0;
    let result = if width.abs() <= NEARLY_ZERO {
        start.1.midpoint(end.1)
    } else {
        let (first_x, first_y, second_x, second_y) = (
            f64::from(start.0),
            f64::from(start.1),
            f64::from(end.0),
            f64::from(end.1),
        );
        (first_y + (f64::from(level) - first_x) * (second_y - first_y) / (second_x - first_x))
            .to_f32()
            .unwrap_or(f32::NAN)
    };
    let (low, high) = (start.1.min(end.1), start.1.max(end.1));
    result.clamp(low, high)
}

/// `SkLineClipper::ClipLine` of a line of a convex outline: the parts
/// inside `clip`, `(left, top, right, bottom)`; a part beyond a side
/// becomes a vertical line on it.
fn clip_line(
    (start, end): ((f32, f32), (f32, f32)),
    (left, top, right, bottom): (f32, f32, f32, f32),
    shape: Shape,
) -> Vec<(f32, f32)> {
    let start_is_upper = start.1 < end.1;
    let (upper, lower) = if start_is_upper {
        (start, end)
    } else {
        (end, start)
    };
    if lower.1 <= top || upper.1 >= bottom {
        return Vec::new();
    }
    let (mut clipped_upper, mut clipped_lower) = (upper, lower);
    if upper.1 < top {
        clipped_upper = (intersect_horizontal(start, end, top), top);
    }
    if clipped_lower.1 > bottom {
        clipped_lower = (intersect_horizontal(start, end, bottom), bottom);
    }
    let clipped = if start_is_upper {
        (clipped_upper, clipped_lower)
    } else {
        (clipped_lower, clipped_upper)
    };
    let reverse = start.0 >= end.0;
    let (leftward, rightward) = if reverse {
        (clipped.1, clipped.0)
    } else {
        (clipped.0, clipped.1)
    };
    if rightward.0 <= left {
        return vec![(left, clipped.0.1), (left, clipped.1.1)];
    }
    if leftward.0 >= right {
        if shape == Shape::Concave {
            return Vec::new();
        }
        return vec![(right, clipped.0.1), (right, clipped.1.1)];
    }
    let mut parts = Vec::new();
    if leftward.0 < left {
        parts.push((left, leftward.1));
        parts.push((left, intersect_vertical(clipped.0, clipped.1, left)));
    } else {
        parts.push(leftward);
    }
    if rightward.0 > right {
        parts.push((right, intersect_vertical(clipped.0, clipped.1, right)));
        parts.push((right, rightward.1));
    } else {
        parts.push(rightward);
    }
    if reverse {
        parts.reverse();
    }
    parts
}

/// Where the alphas go: the mask of a small outline, or the canvas row by
/// row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    /// `MaskAdditiveBlitter`.
    Mask,
    /// `RunBasedAdditiveBlitter`.
    Runs,
    /// `SafeRLEAdditiveBlitter`: the run blitter whose additions clamp
    /// at 255, for an outline that is not convex.
    SafeRuns,
}

/// The alphas of the outline over its rows and columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Alphas {
    /// The first column.
    pub(crate) left: i32,
    /// The first row.
    pub(crate) top: i32,
    /// The columns.
    pub(crate) width: i32,
    /// The rows.
    pub(crate) height: i32,
    /// Each pixel's alpha, row by row.
    pub(crate) values: Vec<u8>,
    /// Where the alphas go.
    target: Target,
    /// Each pixel the run blitter's buffer added an alpha to, row by row.
    in_runs: Vec<bool>,
    /// `noRealBlitter` of the trapezoid row being blitted: a full row is
    /// added rather than written.
    no_real_blitter: bool,
}

impl Alphas {
    /// Full alphas over `(left, top, right, bottom)`, of `count` pixels.
    pub(crate) fn full((left, top, right, bottom): (i32, i32, i32, i32), count: usize) -> Self {
        Self {
            left,
            top,
            width: right - left,
            height: bottom - top,
            values: vec![FULL_ALPHA; count],
            target: Target::Runs,
            in_runs: Vec::new(),
            no_real_blitter: false,
        }
    }

    /// The index of `(column, row)` in the alphas, `None` outside.
    fn index(&self, column: i32, row: i32) -> Option<usize> {
        let (column, row) = (column - self.left, row - self.top);
        if column < 0 || row < 0 || column >= self.width || row >= self.height {
            return None;
        }
        usize::try_from(row * self.width + column).ok()
    }

    /// Whether the mask blitter made the alphas, which the real blitter
    /// then draws as a mask (`blitMask`).
    pub(crate) fn is_mask(&self) -> bool {
        self.target == Target::Mask
    }

    /// The alpha at `(column, row)`, 0 outside.
    pub(crate) fn at(&self, column: i32, row: i32) -> u8 {
        self.index(column, row)
            .and_then(|index| self.values.get(index).copied())
            .unwrap_or(0)
    }

    /// The alpha at `(column, row)`, `None` outside.
    fn slot(&mut self, column: i32, row: i32) -> Option<&mut u8> {
        let index = self.index(column, row)?;
        self.values.get_mut(index)
    }

    /// `add_alpha`: an addition that turns 256 into 255; for the run
    /// blitter, into its buffer of the row, which its flush snaps.
    fn add(&mut self, column: i32, row: i32, alpha: u8) {
        if self.target == Target::SafeRuns {
            self.mark_in_runs(column, row);
            self.add_safely(column, row, alpha);
            return;
        }
        if self.target == Target::Runs
            && let Some(index) = self.index(column, row)
        {
            if self.in_runs.is_empty() {
                self.in_runs = vec![false; self.values.len()];
            }
            if let Some(flag) = self.in_runs.get_mut(index) {
                *flag = true;
            }
        }
        if let Some(slot) = self.slot(column, row) {
            let sum = u16::from(*slot) + u16::from(alpha);
            *slot = u8::try_from(sum - (sum >> 8)).unwrap_or(FULL_ALPHA);
        }
    }

    /// The pixel `(column, row)` is in the run blitter's buffer.
    fn mark_in_runs(&mut self, column: i32, row: i32) {
        let Some(index) = self.index(column, row) else {
            return;
        };
        if self.in_runs.is_empty() {
            self.in_runs = vec![false; self.values.len()];
        }
        if let Some(flag) = self.in_runs.get_mut(index) {
            *flag = true;
        }
    }

    /// Whether a blit of `full` goes to the real blitter: a full row,
    /// unless `noRealBlitter`.
    const fn is_real(&self, full: u8) -> bool {
        full == FULL_ALPHA && !self.no_real_blitter
    }

    /// `RunBasedAdditiveBlitter::flush` of each row: the alphas its buffer
    /// added are snapped, below 8 to none and above 247 to full, before
    /// the real blitter draws them. Each row's buffer holds only that
    /// row's partial alphas, and no whole-row write reaches a pixel of it,
    /// so snapping every buffered pixel at the end is the same.
    fn flush_runs(&mut self) {
        for (value, buffered) in self.values.iter_mut().zip(&self.in_runs) {
            if !*buffered {
                continue;
            }
            if *value > RUN_ALPHA_LIMITS.1 {
                *value = FULL_ALPHA;
            } else if *value < RUN_ALPHA_LIMITS.0 {
                *value = 0;
            }
        }
    }

    /// `safely_add_alpha`: an addition clamped to 255.
    fn add_safely(&mut self, column: i32, row: i32, alpha: u8) {
        if let Some(slot) = self.slot(column, row) {
            *slot = slot.saturating_add(alpha);
        }
    }

    /// A direct write of the alpha.
    fn set(&mut self, column: i32, row: i32, alpha: u8) {
        if let Some(slot) = self.slot(column, row) {
            *slot = alpha;
        }
    }

    /// `blitV` of the real blitter, or the mask's: written where the alpha
    /// is not 0.
    fn write_column(&mut self, column: i32, row: i32, height: i32, alpha: u8) {
        if alpha == 0 {
            return;
        }
        for offset in 0..height {
            self.set(column, row + offset, alpha);
        }
    }

    /// `blitRect`: full alphas.
    fn write_rectangle(&mut self, column: i32, row: i32, width: i32, height: i32) {
        for down in 0..height {
            for across in 0..width {
                self.set(column + across, row + down, FULL_ALPHA);
            }
        }
    }

    /// `blitAntiRect`.
    fn write_anti_rectangle(
        &mut self,
        (column, row, width, height): (i32, i32, i32, i32),
        (left_alpha, right_alpha): (u8, u8),
    ) {
        self.write_column(column, row, height, left_alpha);
        if width > 0 {
            self.write_rectangle(column + 1, row, width, height);
        }
        self.write_column(column + 1 + width, row, height, right_alpha);
    }

    /// `blit_single_alpha`.
    fn single(&mut self, (column, row): (i32, i32), alpha: u8, full: u8) {
        if self.is_real(full) {
            self.set(column, row, alpha);
            return;
        }
        let partial = partial_alpha(alpha, full);
        match self.target {
            Target::Mask => self.add_safely(column, row, partial),
            Target::Runs | Target::SafeRuns => self.add(column, row, partial),
        }
    }

    /// `blit_two_alphas`.
    fn two(&mut self, (column, row): (i32, i32), (first, second): (u8, u8), full: u8) {
        match (self.target, self.is_real(full)) {
            (Target::Mask, _) => {
                self.add_safely(column, row, first);
                self.add_safely(column + 1, row, second);
            }
            (Target::Runs | Target::SafeRuns, true) => {
                self.set(column, row, first);
                self.set(column + 1, row, second);
            }
            (Target::Runs | Target::SafeRuns, false) => {
                self.add(column, row, first);
                self.add(column + 1, row, second);
            }
        }
    }

    /// `blit_full_alpha`.
    fn full_run(&mut self, (column, row): (i32, i32), length: i32, full: u8) {
        for offset in 0..length {
            match (self.target, self.is_real(full)) {
                (Target::Mask, _) => self.add_safely(column + offset, row, full),
                (Target::Runs | Target::SafeRuns, true) => self.set(column + offset, row, full),
                (Target::Runs | Target::SafeRuns, false) => self.add(column + offset, row, full),
            }
        }
    }

    /// The end of `blit_aaa_trapezoid_row`: the row's alphas from
    /// `column` on.
    fn row(&mut self, (column, row): (i32, i32), alphas: &[u8], full: u8) {
        for (offset, alpha) in (0..).zip(alphas) {
            match (self.target, self.is_real(full)) {
                (Target::Mask, _) => self.add_safely(column + offset, row, *alpha),
                (Target::Runs | Target::SafeRuns, true) => self.set(column + offset, row, *alpha),
                (Target::Runs | Target::SafeRuns, false) => {
                    self.add(column + offset, row, *alpha);
                }
            }
        }
    }
}

/// `trapezoid_to_alpha`.
fn trapezoid_alpha(first: i32, second: i32) -> u8 {
    let area = first.wrapping_add(second) / 2;
    byte(area >> 8)
}

/// The low byte of `value`, as `SkTo<SkAlpha>` keeps it.
fn byte(value: i32) -> u8 {
    u8::try_from(value & 0xFF).unwrap_or(0)
}

/// `partial_triangle_to_alpha`.
fn partial_triangle_alpha(first: i32, second: i32) -> u8 {
    let area = (first >> 11)
        .wrapping_mul(first >> 11)
        .wrapping_mul(second >> 11);
    byte((area >> 8) & 0xFF)
}

/// `get_partial_alpha(alpha, partialHeight)` of 16.16.
fn partial_height_alpha(alpha: u8, height: i32) -> u8 {
    byte(
        i32::from(alpha)
            .wrapping_mul(height)
            .wrapping_add(FIXED_ONE >> 1)
            >> 16,
    )
}

/// `get_partial_alpha(alpha, fullAlpha)`.
fn partial_alpha(alpha: u8, full: u8) -> u8 {
    byte((i32::from(alpha) * i32::from(full)) >> 8)
}

/// `fixed_to_alpha`.
fn fixed_alpha(value: i32) -> u8 {
    partial_height_alpha(FULL_ALPHA, value)
}

/// `approximate_intersection`.
fn approximate_intersection(mut first: (i32, i32), mut second: (i32, i32)) -> i32 {
    if first.0 > first.1 {
        first = (first.1, first.0);
    }
    if second.0 > second.1 {
        second = (second.1, second.0);
    }
    first.0.max(second.0).wrapping_add(first.1.min(second.1)) / 2
}

/// `compute_alpha_above_line`.
fn alpha_above_line(alphas: &mut [u8], (left, right): (i32, i32), slope: i32, full: u8) {
    let last_column = ceil_to_int(right);
    if last_column == 0 {
        return;
    }
    let mut set = |index: i32, value: u8| {
        if let Some(slot) = usize::try_from(index)
            .ok()
            .and_then(|at| alphas.get_mut(at))
        {
            *slot = value;
        }
    };
    if last_column == 1 {
        set(
            0,
            partial_alpha(byte(((last_column << 17) - left - right) >> 9), full),
        );
        return;
    }
    let first = FIXED_ONE - left;
    let last = right - ((last_column - 1) << 16);
    let first_height = fixed_multiply(first, slope);
    set(0, byte(fixed_multiply(first, first_height) >> 9));
    let mut alpha16 = saturating_add(first_height, slope >> 1);
    for index in 1..last_column - 1 {
        set(index, byte(alpha16 >> 8));
        alpha16 = saturating_add(alpha16, slope);
    }
    set(
        last_column - 1,
        full.wrapping_sub(partial_triangle_alpha(last, slope)),
    );
}

/// `compute_alpha_below_line`.
fn alpha_below_line(alphas: &mut [u8], (left, right): (i32, i32), slope: i32, full: u8) {
    let last_column = ceil_to_int(right);
    if last_column == 0 {
        return;
    }
    let mut set = |index: i32, value: u8| {
        if let Some(slot) = usize::try_from(index)
            .ok()
            .and_then(|at| alphas.get_mut(at))
        {
            *slot = value;
        }
    };
    if last_column == 1 {
        set(0, partial_alpha(trapezoid_alpha(left, right), full));
        return;
    }
    let first = FIXED_ONE - left;
    let last = right - ((last_column - 1) << 16);
    let last_height = fixed_multiply(last, slope);
    set(
        last_column - 1,
        byte(fixed_multiply(last, last_height) >> 9),
    );
    let mut alpha16 = saturating_add(last_height, slope >> 1);
    let mut index = last_column - 2;
    while index > 0 {
        set(index, byte((alpha16 >> 8) & 0xFF));
        alpha16 = saturating_add(alpha16, slope);
        index -= 1;
    }
    set(0, full.wrapping_sub(partial_triangle_alpha(first, slope)));
}

/// A trapezoid of a row: its upper and lower left and right edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Trapezoid {
    /// `ul`.
    upper_left: i32,
    /// `ur`.
    upper_right: i32,
    /// `ll`.
    lower_left: i32,
    /// `lr`.
    lower_right: i32,
    /// `lDY`.
    left_slope: i32,
    /// `rDY`.
    right_slope: i32,
}

/// `blit_aaa_trapezoid_row`.
fn aaa_trapezoid_row(target: &mut Alphas, row: i32, shape: Trapezoid, full: u8) {
    let first_column = floor_to_int(shape.upper_left);
    let end_column = ceil_to_int(shape.lower_right);
    let length = end_column - first_column;
    if length == 1 {
        let alpha = trapezoid_alpha(
            shape.upper_right - shape.upper_left,
            shape.lower_right - shape.lower_left,
        );
        target.single((first_column, row), alpha, full);
        return;
    }
    let Ok(count) = usize::try_from(length) else {
        return;
    };
    let mut alphas = vec![full; count];
    let mut temporary = vec![0_u8; count + 1];
    let at = |column: i32| usize::try_from(column - first_column).ok();
    let upper_left_column = floor_to_int(shape.upper_left);
    let lower_left_column = ceil_to_int(shape.lower_left);
    if upper_left_column + 2 == lower_left_column {
        let first = int_to_fixed(upper_left_column) + FIXED_ONE - shape.upper_left;
        let second = shape.lower_left - shape.upper_left - first;
        let first_alpha = full.wrapping_sub(partial_triangle_alpha(first, shape.left_slope));
        let second_alpha = partial_triangle_alpha(second, shape.left_slope);
        for (index, cut) in [(0, first_alpha), (1, second_alpha)] {
            if let Some(slot) = alphas.get_mut(index) {
                *slot = slot.saturating_sub(cut);
            }
        }
    } else {
        if let Some(part) = at(upper_left_column).and_then(|start| temporary.get_mut(start..)) {
            alpha_below_line(
                part,
                (
                    shape.upper_left - int_to_fixed(upper_left_column),
                    shape.lower_left - int_to_fixed(upper_left_column),
                ),
                shape.left_slope,
                full,
            );
        }
        for column in upper_left_column..lower_left_column {
            if let Some(index) = at(column) {
                let cut = temporary.get(index).copied().unwrap_or(0);
                if let Some(slot) = alphas.get_mut(index) {
                    *slot = slot.saturating_sub(cut);
                }
            }
        }
    }
    let upper_right_column = floor_to_int(shape.upper_right);
    let lower_right_column = ceil_to_int(shape.lower_right);
    if upper_right_column + 2 == lower_right_column {
        let first = int_to_fixed(upper_right_column) + FIXED_ONE - shape.upper_right;
        let second = shape.lower_right - shape.upper_right - first;
        let first_alpha = partial_triangle_alpha(first, shape.right_slope);
        let second_alpha = full.wrapping_sub(partial_triangle_alpha(second, shape.right_slope));
        for (index, cut) in [(count - 2, first_alpha), (count - 1, second_alpha)] {
            if let Some(slot) = alphas.get_mut(index) {
                *slot = slot.saturating_sub(cut);
            }
        }
    } else {
        if let Some(part) = at(upper_right_column).and_then(|start| temporary.get_mut(start..)) {
            alpha_above_line(
                part,
                (
                    shape.upper_right - int_to_fixed(upper_right_column),
                    shape.lower_right - int_to_fixed(upper_right_column),
                ),
                shape.right_slope,
                full,
            );
        }
        for column in upper_right_column..lower_right_column {
            if let Some(index) = at(column) {
                let cut = temporary.get(index).copied().unwrap_or(0);
                if let Some(slot) = alphas.get_mut(index) {
                    *slot = slot.saturating_sub(cut);
                }
            }
        }
    }
    target.row((first_column, row), &alphas, full);
}

/// `blit_trapezoid_row`.
fn trapezoid_row(target: &mut Alphas, row: i32, mut shape: Trapezoid, full: u8) {
    if shape.upper_left > shape.upper_right {
        return;
    }
    if shape.lower_left > shape.lower_right {
        let met = approximate_intersection(
            (shape.upper_left, shape.lower_left),
            (shape.upper_right, shape.lower_right),
        );
        shape.lower_left = met;
        shape.lower_right = met;
    }
    if shape.upper_left == shape.upper_right && shape.lower_left == shape.lower_right {
        return;
    }
    if shape.upper_left > shape.lower_left {
        std::mem::swap(&mut shape.upper_left, &mut shape.lower_left);
    }
    if shape.upper_right > shape.lower_right {
        std::mem::swap(&mut shape.upper_right, &mut shape.lower_right);
    }
    let join_left = ceil_to_fixed(shape.lower_left);
    let join_right = floor_to_fixed(shape.upper_right);
    if join_left > join_right {
        aaa_trapezoid_row(target, row, shape, full);
        return;
    }
    if shape.upper_left < join_left {
        let length = ceil_to_int(join_left - shape.upper_left);
        if length == 1 {
            let alpha = trapezoid_alpha(join_left - shape.upper_left, join_left - shape.lower_left);
            target.single((shape.upper_left >> 16, row), alpha, full);
        } else if length == 2 {
            let first = join_left - FIXED_ONE - shape.upper_left;
            let second = shape.lower_left - shape.upper_left - first;
            let first_alpha = partial_triangle_alpha(first, shape.left_slope);
            let second_alpha = full.wrapping_sub(partial_triangle_alpha(second, shape.left_slope));
            target.two(
                (shape.upper_left >> 16, row),
                (first_alpha, second_alpha),
                full,
            );
        } else {
            aaa_trapezoid_row(
                target,
                row,
                Trapezoid {
                    upper_right: join_left,
                    lower_right: join_left,
                    right_slope: MAX_S32,
                    ..shape
                },
                full,
            );
        }
    }
    if join_left < join_right {
        target.full_run(
            (floor_to_int(join_left), row),
            floor_to_int(join_right - join_left),
            full,
        );
    }
    if shape.lower_right > join_right {
        let length = ceil_to_int(shape.lower_right - join_right);
        if length == 1 {
            let alpha = trapezoid_alpha(
                shape.upper_right - join_right,
                shape.lower_right - join_right,
            );
            target.single((join_right >> 16, row), alpha, full);
        } else if length == 2 {
            let first = join_right + FIXED_ONE - shape.upper_right;
            let second = shape.lower_right - shape.upper_right - first;
            let first_alpha = full.wrapping_sub(partial_triangle_alpha(first, shape.right_slope));
            let second_alpha = partial_triangle_alpha(second, shape.right_slope);
            target.two((join_right >> 16, row), (first_alpha, second_alpha), full);
        } else {
            aaa_trapezoid_row(
                target,
                row,
                Trapezoid {
                    upper_left: join_right,
                    lower_left: join_right,
                    left_slope: MAX_S32,
                    ..shape
                },
                full,
            );
        }
    }
}

/// `is_smooth_enough` of two line edges.
fn smooth_pair(this: &Edge, next: &Edge) -> bool {
    if let Some(is_smooth) = this.curve_is_smooth() {
        return is_smooth;
    }
    (i64::from(next.dx) - i64::from(this.dx)).abs() <= i64::from(FIXED_ONE)
        && next.lower_y - next.upper_y >= FIXED_ONE
}

/// `is_smooth_enough` of the left, right and next edges.
fn smooth_enough(edges: &[Edge], (left, right, current): (usize, usize, usize), stop: i32) -> bool {
    let (Some(left_edge), Some(right_edge), Some(current_edge)) =
        (edges.get(left), edges.get(right), edges.get(current))
    else {
        return false;
    };
    if current_edge.upper_y >= stop.wrapping_shl(16) {
        return false;
    }
    if left_edge.lower_y.wrapping_add(FIXED_ONE) < right_edge.lower_y {
        return smooth_pair(left_edge, current_edge);
    }
    if left_edge.lower_y > right_edge.lower_y.wrapping_add(FIXED_ONE) {
        return smooth_pair(right_edge, current_edge);
    }
    let Some(mut next_edge) = edges.get(current + 1) else {
        return false;
    };
    if next_edge.upper_y >= stop << 16 {
        return false;
    }
    let mut current_edge = current_edge;
    if next_edge.upper_x < current_edge.upper_x {
        std::mem::swap(&mut current_edge, &mut next_edge);
    }
    smooth_pair(left_edge, current_edge) && smooth_pair(right_edge, next_edge)
}

/// `aaa_walk_convex_edges` over `edges`, sorted, the tail last.
#[expect(
    clippy::too_many_lines,
    reason = "One function of the original, statement by statement"
)]
fn walk_convex(
    edges: &mut [Edge],
    target: &mut Alphas,
    (start_y, stop_y): (i32, i32),
    bounds: (i32, i32),
) {
    let (left_bound, right_bound) = bounds;
    let (mut left, mut right, mut current) = (0_usize, 1_usize, 2_usize);
    let read = |edges: &[Edge], index: usize| edges.get(index).copied().unwrap_or(Edge::tail());
    let _ = start_y;
    let mut scan_y = read(edges, left).upper_y.max(read(edges, right).upper_y);
    loop {
        while read(edges, left).lower_y <= scan_y || read(edges, right).lower_y <= scan_y {
            while read(edges, left).lower_y <= scan_y {
                if edges.get_mut(left).is_some_and(Edge::update_curve) {
                    continue;
                }
                if floor_to_int(read(edges, current).upper_y) >= stop_y {
                    return;
                }
                left = current;
                current += 1;
            }
            while read(edges, right).lower_y <= scan_y {
                if edges.get_mut(right).is_some_and(Edge::update_curve) {
                    continue;
                }
                if floor_to_int(read(edges, current).upper_y) >= stop_y {
                    return;
                }
                right = current;
                current += 1;
            }
            scan_y = scan_y
                .max(read(edges, left).upper_y)
                .max(read(edges, right).upper_y);
        }
        if floor_to_int(scan_y) >= stop_y {
            return;
        }
        for index in [left, right] {
            if let Some(edge) = edges.get_mut(index) {
                edge.go_y(scan_y);
            }
        }
        let (left_edge, right_edge) = (read(edges, left), read(edges, right));
        if left_edge.current_x > right_edge.current_x
            || (left_edge.current_x == right_edge.current_x && left_edge.dx > right_edge.dx)
        {
            std::mem::swap(&mut left, &mut right);
        }
        let (left_edge, right_edge) = (read(edges, left), read(edges, right));
        let mut bottom = left_edge.lower_y.min(right_edge.lower_y);
        if smooth_enough(edges, (left, right, current), stop_y) {
            bottom = ceil_to_fixed(bottom);
        }
        bottom = bottom.min(int_to_fixed(stop_y));
        let mut left_x = left_edge.current_x.clamp(left_bound, right_bound);
        let left_step = left_edge.dx;
        let mut right_x = right_edge.current_x.clamp(left_bound, right_bound);
        let right_step = right_edge.dx;
        if left_step | right_step == 0 {
            walk_vertical(target, (left_x, right_x), (scan_y, bottom));
            scan_y = bottom;
        } else {
            let snap_half = SNAP_DIGIT >> 1;
            let snap_mask = -1 ^ (SNAP_DIGIT - 1);
            left_x += snap_half;
            right_x += snap_half;
            let minimum = left_bound + snap_half;
            let maximum = right_bound + snap_half;
            let mut count = ceil_to_int(bottom) - floor_to_int(scan_y);
            let slopes = (left_edge.dy, right_edge.dy);
            let step = |target: &mut Alphas,
                        scan_y: i32,
                        rise: i32,
                        full: u8,
                        (left_x, right_x): (i32, i32)| {
                let next_left =
                    saturating_add(left_x, fixed_multiply(left_step, rise)).clamp(minimum, maximum);
                let next_right = saturating_add(right_x, fixed_multiply(right_step, rise))
                    .clamp(minimum, maximum);
                trapezoid_row(
                    target,
                    scan_y >> 16,
                    Trapezoid {
                        upper_left: left_x & snap_mask,
                        upper_right: right_x & snap_mask,
                        lower_left: next_left & snap_mask,
                        lower_right: next_right & snap_mask,
                        left_slope: slopes.0,
                        right_slope: slopes.1,
                    },
                    full,
                );
                (next_left, next_right)
            };
            if count > 1 {
                if floor_to_fixed(scan_y) != scan_y {
                    count -= 1;
                    let next_y = ceil_to_fixed(scan_y + 1);
                    let rise = next_y - scan_y;
                    (left_x, right_x) = step(
                        target,
                        scan_y,
                        rise,
                        partial_height_alpha(FULL_ALPHA, rise),
                        (left_x, right_x),
                    );
                    scan_y = next_y;
                }
                while count > 1 {
                    count -= 1;
                    let next_y = scan_y + FIXED_ONE;
                    let next_left = saturating_add(left_x, left_step).clamp(minimum, maximum);
                    let next_right = saturating_add(right_x, right_step).clamp(minimum, maximum);
                    trapezoid_row(
                        target,
                        scan_y >> 16,
                        Trapezoid {
                            upper_left: left_x & snap_mask,
                            upper_right: right_x & snap_mask,
                            lower_left: next_left & snap_mask,
                            lower_right: next_right & snap_mask,
                            left_slope: slopes.0,
                            right_slope: slopes.1,
                        },
                        FULL_ALPHA,
                    );
                    (left_x, right_x) = (next_left, next_right);
                    scan_y = next_y;
                }
            }
            let rise = bottom - scan_y;
            (left_x, right_x) = step(
                target,
                scan_y,
                rise,
                partial_height_alpha(FULL_ALPHA, rise),
                (left_x, right_x),
            );
            scan_y = bottom;
            left_x -= snap_half;
            right_x -= snap_half;
        }
        for (index, place) in [(left, left_x), (right, right_x)] {
            if let Some(edge) = edges.get_mut(index) {
                edge.current_x = place;
                edge.current_y = scan_y;
            }
        }
    }
}

/// The branch of `aaa_walk_convex_edges` for two vertical edges: a
/// rectangle from `left` to `right` and `top` to `bottom`.
fn walk_vertical(target: &mut Alphas, (left, right): (i32, i32), (top, bottom): (i32, i32)) {
    let full_left = ceil_to_int(left);
    let full_right = floor_to_int(right);
    let partial_left = int_to_fixed(full_left) - left;
    let partial_right = right - int_to_fixed(full_right);
    let full_top = ceil_to_int(top);
    let full_bottom = floor_to_int(bottom);
    let mut partial_top = int_to_fixed(full_top) - top;
    let mut partial_bottom = bottom - int_to_fixed(full_bottom);
    if full_top > full_bottom {
        partial_top -= FIXED_ONE - partial_bottom;
        partial_bottom = 0;
    }
    if full_right >= full_left {
        if partial_top > 0 {
            if partial_left > 0 {
                target.add(
                    full_left - 1,
                    full_top - 1,
                    fixed_alpha(fixed_multiply(partial_top, partial_left)),
                );
            }
            for column in full_left..full_right {
                target.add(column, full_top - 1, fixed_alpha(partial_top));
            }
            if partial_right > 0 {
                target.add(
                    full_right,
                    full_top - 1,
                    fixed_alpha(fixed_multiply(partial_top, partial_right)),
                );
            }
        }
        if full_bottom > full_top
            && (full_right > full_left
                || fixed_alpha(partial_left) > 0
                || fixed_alpha(partial_right) > 0)
        {
            target.write_anti_rectangle(
                (
                    full_left - 1,
                    full_top,
                    full_right - full_left,
                    full_bottom - full_top,
                ),
                (fixed_alpha(partial_left), fixed_alpha(partial_right)),
            );
        }
        if partial_bottom > 0 {
            if partial_left > 0 {
                target.add(
                    full_left - 1,
                    full_bottom,
                    fixed_alpha(fixed_multiply(partial_bottom, partial_left)),
                );
            }
            for column in full_left..full_right {
                target.add(column, full_bottom, fixed_alpha(partial_bottom));
            }
            if partial_right > 0 {
                target.add(
                    full_right,
                    full_bottom,
                    fixed_alpha(fixed_multiply(partial_bottom, partial_right)),
                );
            }
        }
    } else {
        let width = right - left;
        if width > 0 {
            if partial_top > 0 {
                target.add(
                    full_left - 1,
                    full_top - 1,
                    fixed_alpha(fixed_multiply(partial_top, width)),
                );
            }
            if full_bottom > full_top {
                target.write_column(
                    full_left - 1,
                    full_top,
                    full_bottom - full_top,
                    fixed_alpha(width),
                );
            }
            if partial_bottom > 0 {
                target.add(
                    full_left - 1,
                    full_bottom,
                    fixed_alpha(fixed_multiply(partial_bottom, width)),
                );
            }
        }
    }
}

/// `scalar_to_alpha` of `blitFatAntiRect`.
fn fat_alpha(share: f32) -> u8 {
    let alpha = (share * 255.0).trunc().to_u8().unwrap_or(0);
    if alpha > FAT_ALPHA_LIMITS.1 {
        return FULL_ALPHA;
    }
    if alpha < FAT_ALPHA_LIMITS.0 {
        return 0;
    }
    alpha
}

/// `blitFatAntiRect` of the rectangle `(left, top, right, bottom)`.
fn fat_rectangle(
    target: &mut Alphas,
    (left, top, right, bottom): (f32, f32, f32, f32),
) -> Option<()> {
    let bounds = (
        left.floor().to_i32()?,
        top.floor().to_i32()?,
        right.ceil().to_i32()?,
        bottom.ceil().to_i32()?,
    );
    let (width, height) = (bounds.2 - bounds.0, bounds.3 - bounds.1);
    if height == 0 {
        return Some(());
    }
    let partial_left = (bounds.0 + 1).to_f32()? - left;
    let partial_right = right - (bounds.2 - 1).to_f32()?;
    let mut partial_top = (bounds.1 + 1).to_f32()? - top;
    let partial_bottom = bottom - (bounds.3 - 1).to_f32()?;
    if height == 1 {
        partial_top = bottom - top;
    }
    let mut edge_row = |row: i32, share: f32| {
        target.set(bounds.0, row, fat_alpha(partial_left * share));
        for column in bounds.0 + 1..bounds.2 - 1 {
            target.set(column, row, fat_alpha(share));
        }
        target.set(bounds.2 - 1, row, fat_alpha(partial_right * share));
    };
    edge_row(bounds.1, partial_top);
    if height > 2 {
        target.write_anti_rectangle(
            (bounds.0, bounds.1 + 1, width - 2, height - 2),
            (fat_alpha(partial_left), fat_alpha(partial_right)),
        );
    }
    if height > 1 {
        let mut edge_row = |row: i32, share: f32| {
            target.set(bounds.0, row, fat_alpha(partial_left * share));
            for column in bounds.0 + 1..bounds.2 - 1 {
                target.set(column, row, fat_alpha(share));
            }
            target.set(bounds.2 - 1, row, fat_alpha(partial_right * share));
        };
        edge_row(bounds.3 - 1, partial_bottom);
    }
    Some(())
}

/// The alphas the canvas gives the convex quadrilateral `corners`, in the
/// canvas's pixels, within the clip `(left, top, right, bottom)`;
/// `rectangle` where the quadrilateral is an upright rectangle.
pub(crate) fn coverage(
    corners: [(f32, f32); 4],
    clip: (i32, i32, i32, i32),
    rectangle: Option<(f32, f32, f32, f32)>,
) -> Option<Alphas> {
    polygon_coverage(&corners, clip, rectangle, Blitting::Chosen)
}

/// Which additive blitter `AAAFillPath` takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Blitting {
    /// The mask for a small outline (or the fat rectangle where it is an
    /// upright rectangle), the run blitter otherwise.
    Chosen,
    /// `forceRLE`: the run blitter, as under an antialiased clip.
    Runs,
}

/// The alphas the canvas gives the convex polygon `corners` (closed, in
/// drawing order), in the canvas's pixels, within the clip `(left, top,
/// right, bottom)`; `rectangle` where the polygon is an upright
/// rectangle (`isRect`).
pub(crate) fn polygon_coverage(
    corners: &[(f32, f32)],
    clip: (i32, i32, i32, i32),
    rectangle: Option<(f32, f32, f32, f32)>,
    blitting: Blitting,
) -> Option<Alphas> {
    path_coverage(&[corners], (clip, rectangle), blitting, Shape::Convex)
}

/// `(left, top, right, bottom)` in whole pixels.
type PixelBounds = (i32, i32, i32, i32);

/// `(left, top, right, bottom)` of an upright rectangle.
type UprightRectangle = (f32, f32, f32, f32);

/// The alphas the canvas gives the path of closed `contours` filled by
/// the nonzero winding rule, in the canvas's pixels, within `clip`
/// `(left, top, right, bottom)`; the rectangle `(left, top, right,
/// bottom)` where the path is one upright rectangle (`isRect`).
pub(crate) fn path_coverage(
    contours: &[&[(f32, f32)]],
    (clip, rectangle): (PixelBounds, Option<UprightRectangle>),
    blitting: Blitting,
    shape: Shape,
) -> Option<Alphas> {
    let bounds = contours.iter().flat_map(|contour| contour.iter()).fold(
        (
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ),
        |(left, top, right, bottom), (horizontal, vertical)| {
            (
                left.min(*horizontal),
                top.min(*vertical),
                right.max(*horizontal),
                bottom.max(*vertical),
            )
        },
    );
    let point_count = contours.iter().map(|contour| contour.len()).sum::<usize>();
    fill_outline(
        (bounds, point_count),
        (clip, rectangle),
        (blitting, shape),
        |edges, is_contained, clip_rectangle| {
            for corners in contours {
                let count = corners.len();
                for index in 0..count {
                    let (Some(start), Some(end)) =
                        (corners.get(index), corners.get((index + 1) % count))
                    else {
                        continue;
                    };
                    if is_contained {
                        add_line(edges, (*start, *end), shape);
                    } else {
                        let parts = clip_line((*start, *end), clip_rectangle, shape);
                        for pair in parts.windows(2) {
                            if let [first, second] = pair {
                                add_line(edges, (*first, *second), shape);
                            }
                        }
                    }
                }
            }
            Some(())
        },
    )
}

/// One edge of a path as its edge iterator gives it (`SkPathEdgeIter`):
/// the closing line of each contour is one more line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Segment {
    /// A line.
    Line([(f32, f32); 2]),
    /// A quadratic curve.
    Quadratic([(f32, f32); 3]),
    /// A cubic curve.
    Cubic([(f32, f32); 4]),
}

/// The alphas the canvas gives the path of `segments`, of `point_count`
/// points and bounds `bounds` (all its points, control points included),
/// filled by the nonzero winding rule within `clip`, `rectangle` where the
/// path is one upright rectangle (`isRect`); a curve is cut where
/// its `y` turns and stepped as the analytic antialiasing steps it.
///
/// A path not within the clip has its segments clipped first
/// ([`clip_segment`], `SkEdgeBuilder::build` with a clip), the curves
/// then taken as they come; a clipped part with a coordinate that is not
/// finite leaves the path undrawn (`None`).
pub(crate) fn segments_coverage(
    segments: &[Segment],
    (point_count, bounds): (usize, (f32, f32, f32, f32)),
    (clip, rectangle): (PixelBounds, Option<UprightRectangle>),
    shape: Shape,
) -> Option<Alphas> {
    fill_outline(
        (bounds, point_count),
        (clip, rectangle),
        (Blitting::Chosen, shape),
        |edges, is_contained, clip_rectangle| {
            for segment in segments {
                match segment {
                    _ if !is_contained => {
                        for part in clip_segment(segment, clip_rectangle, shape) {
                            let is_finite = match &part {
                                Segment::Line(points) => {
                                    points.iter().copied().all(is_finite_point)
                                }
                                Segment::Quadratic(points) => {
                                    points.iter().copied().all(is_finite_point)
                                }
                                Segment::Cubic(points) => {
                                    points.iter().copied().all(is_finite_point)
                                }
                            };
                            if !is_finite {
                                return None;
                            }
                            match part {
                                Segment::Line([start, end]) => add_line(edges, (start, end), shape),
                                Segment::Quadratic(points) => {
                                    edges.extend(Edge::quadratic(points));
                                }
                                Segment::Cubic(points) => edges.extend(Edge::cubic(points)),
                            }
                        }
                    }
                    Segment::Line([start, end]) => add_line(edges, (*start, *end), shape),
                    Segment::Quadratic(points) => {
                        for part in chop_quadratic_at_y_extrema(*points) {
                            edges.extend(Edge::quadratic(part));
                        }
                    }
                    Segment::Cubic(points) => {
                        for part in chop_cubic_at_y_extrema(*points) {
                            edges.extend(Edge::cubic(part));
                        }
                    }
                }
            }
            Some(())
        },
    )
}

/// The alphas of an outline of `bounds` and `point_count` points whose
/// edges `add_edges` builds (given whether the outline is within the
/// clip, and the clip's rectangle), within `clip`; `rectangle` where it
/// is one upright rectangle (`AAAFillPath` after the edge builder).
fn fill_outline(
    (bounds, point_count): ((f32, f32, f32, f32), usize),
    (clip, rectangle): (PixelBounds, Option<UprightRectangle>),
    (blitting, shape): (Blitting, Shape),
    add_edges: impl FnOnce(&mut Vec<Edge>, bool, (f32, f32, f32, f32)) -> Option<()>,
) -> Option<Alphas> {
    let outline = (
        bounds.0.floor().to_i32()?,
        bounds.1.floor().to_i32()?,
        bounds.2.ceil().to_i32()?,
        bounds.3.ceil().to_i32()?,
    );
    if outline.0 >= outline.2 || outline.1 >= outline.3 {
        return None;
    }
    let clipped = (
        outline.0.max(clip.0),
        outline.1.max(clip.1),
        outline.2.min(clip.2),
        outline.3.min(clip.3),
    );
    if clipped.0 >= clipped.2 || clipped.1 >= clipped.3 {
        return None;
    }
    let width = outline.2 - outline.0;
    let storage = i64::from((width + 3) & !3) * i64::from(outline.3 - outline.1);
    let is_small = width <= MASK_WIDTH && storage <= MASK_STORAGE && blitting == Blitting::Chosen;
    let target = match (is_small, shape) {
        (true, _) => Target::Mask,
        (false, Shape::Convex) => Target::Runs,
        (false, Shape::Concave) => Target::SafeRuns,
    };
    let mut alphas = Alphas {
        left: clipped.0,
        top: clipped.1,
        width: clipped.2 - clipped.0,
        height: clipped.3 - clipped.1,
        values: vec![0; usize::try_from((clipped.2 - clipped.0) * (clipped.3 - clipped.1)).ok()?],
        target,
        in_runs: Vec::new(),
        no_real_blitter: false,
    };
    if let (true, Some(upright)) = (is_small, rectangle) {
        {
            let fat = (
                upright.0.max(clip.0.to_f32()?),
                upright.1.max(clip.1.to_f32()?),
                upright.2.min(clip.2.to_f32()?),
                upright.3.min(clip.3.to_f32()?),
            );
            if fat.0 >= fat.2 || fat.1 >= fat.3 {
                return Some(alphas);
            }
            let fat_width = fat.2.ceil().to_i32()? - fat.0.floor().to_i32()?;
            if fat_width >= 3 {
                alphas.target = Target::Runs;
                fat_rectangle(&mut alphas, fat)?;
                return Some(alphas);
            }
        }
    }
    let is_contained =
        outline.0 >= clip.0 && outline.1 >= clip.1 && outline.2 <= clip.2 && outline.3 <= clip.3;
    let mut edges = Vec::new();
    let clip_rectangle = (
        clip.0.to_f32()?,
        clip.1.to_f32()?,
        clip.2.to_f32()?,
        clip.3.to_f32()?,
    );
    add_edges(&mut edges, is_contained, clip_rectangle)?;
    let minimum_edges = match shape {
        Shape::Convex => 2,
        Shape::Concave => 1,
    };
    if edges.len() < minimum_edges {
        return Some(alphas);
    }
    edges.sort_by(|first, second| {
        (first.upper_y, first.current_x, first.dx).cmp(&(
            second.upper_y,
            second.current_x,
            second.dx,
        ))
    });
    edges.push(Edge::tail());
    let mut start_y = outline.1;
    let mut stop_y = outline.3;
    if !is_contained {
        start_y = start_y.max(clip.1);
        stop_y = stop_y.min(clip.3);
    }
    let mut left_bound = int_to_fixed(clip.0);
    let mut right_bound = int_to_fixed(clip.2);
    if is_small {
        left_bound = left_bound.max(int_to_fixed(outline.0));
        right_bound = right_bound.min(int_to_fixed(outline.2));
    }
    match shape {
        Shape::Convex => walk_convex(
            &mut edges,
            &mut alphas,
            (start_y, stop_y),
            (left_bound, right_bound),
        ),
        Shape::Concave => {
            edges.pop();
            let skips_intersections = point_count > usize::try_from((stop_y - start_y) * 2).ok()?;
            let mut list = EdgeList::new(edges);
            walk_edges(
                &mut list,
                &mut alphas,
                (start_y, stop_y),
                (left_bound, right_bound),
                (skips_intersections, blitting == Blitting::Runs),
            );
        }
    }
    alphas.flush_runs();
    Some(alphas)
}

#[cfg(test)]
mod tests;
