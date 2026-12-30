//! The curved edges of the analytic antialiasing (`SkAnalyticQuadraticEdge`,
//! `SkAnalyticCubicEdge`): a curve monotonic in `y` is stepped by forward
//! differences in 16.16 fixed point, each step a line edge whose ends are
//! snapped to quarters of a pixel; the walk asks for the next step when
//! it reaches the line's lower end. The curves are first cut where their
//! `y` turns (`SkChopQuadAtYExtrema`, `SkChopCubicAtYExtrema`), in single
//! precision.
use crate::desktop::game::display::sampling::coverage::{
    ACCURACY, Edge, FIXED_ONE, MAX_S32, dot6_divide, fixed_multiply, inverse_slope, quick_divide,
    snap_y,
};
use num_traits::ToPrimitive;

/// `MAX_COEFF_SHIFT`: at most 64 steps a curve.
const MAX_COEFF_SHIFT: i32 = 6;

/// The steps of a curve edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Curve {
    /// A line: no further step.
    Line,
    /// A quadratic's steps.
    Quadratic(Quadratic),
    /// A cubic's steps.
    Cubic(Cubic),
}

/// The forward differences of a quadratic edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Quadratic {
    /// `fCurveCount`: the steps left.
    count: i32,
    /// `fCurveShift`.
    shift: i32,
    /// `fQx`, `fQy`.
    point: (i32, i32),
    /// `fQDx`, `fQDy`.
    delta: (i32, i32),
    /// `fQDDx`, `fQDDy`.
    second: (i32, i32),
    /// `fQLastX`, `fQLastY`.
    last: (i32, i32),
    /// `fSnappedX`, `fSnappedY`.
    snapped: (i32, i32),
}

/// The forward differences of a cubic edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cubic {
    /// `fCurveCount`: minus the steps left.
    count: i32,
    /// `fCurveShift`, applied to the second differences.
    shift: i32,
    /// `fToFixedShift`, applied to the first differences.
    to_fixed_shift: i32,
    /// `fCx`, `fCy`.
    point: (i32, i32),
    /// `fCDx`, `fCDy`.
    delta: (i32, i32),
    /// `fCDDx`, `fCDDy`.
    second: (i32, i32),
    /// `fCDDDx`, `fCDDDy`.
    third: (i32, i32),
    /// `fCLastX`, `fCLastY`.
    last: (i32, i32),
    /// `fSnappedY`.
    snapped_y: i32,
}

/// `SkFDot6Round`.
const fn dot6_round(value: i32) -> i32 {
    (value + 32) >> 6
}

/// `SkFDot6ToFixed`.
const fn dot6_to_fixed(value: i32) -> i32 {
    value.wrapping_shl(10)
}

/// `SkFixedToFDot6`.
const fn fixed_to_dot6(value: i32) -> i32 {
    value >> 10
}

/// `SkFDot6ToFixedDiv2`.
const fn dot6_to_fixed_half(value: i32) -> i32 {
    value.wrapping_shl(16 - 6 - 1)
}

/// `SkFixedRoundToFixed`.
const fn round_to_fixed(value: i32) -> i32 {
    value.wrapping_add(FIXED_ONE >> 1) & !0xFFFF
}

/// The slope of a step `width` across and `height` down in 26.6
/// (`quick_div`), the largest value for a step of no height.
fn quick_slope(width: i32, height: i32) -> i32 {
    if height == 0 {
        return MAX_S32;
    }
    quick_divide(width, height)
}

/// `cheap_distance`: the larger plus half the smaller.
fn cheap_distance(horizontal: i32, vertical: i32) -> i32 {
    let (horizontal, vertical) = (horizontal.abs(), vertical.abs());
    if horizontal > vertical {
        horizontal + (vertical >> 1)
    } else {
        vertical + (horizontal >> 1)
    }
}

/// `diff_to_shift`.
fn diff_to_shift(horizontal: i32, vertical: i32, shift_aa: i32) -> i32 {
    let mut distance = cheap_distance(horizontal, vertical);
    distance = (distance + (1 << (2 + shift_aa))) >> (3 + shift_aa);
    let leading = i32::try_from(distance.leading_zeros()).unwrap_or(32);
    (32 - leading) >> 1
}

/// A point in 26.6 at the accuracy's scale up: `int(point * 256)`.
fn to_dot6((horizontal, vertical): (f32, f32)) -> Option<(i32, i32)> {
    let scale = 256.0_f32;
    Some((
        (horizontal * scale).trunc().to_i32()?,
        (vertical * scale).trunc().to_i32()?,
    ))
}

impl Edge {
    /// `updateLine`: the edge from `(x0, y0)` to `(x1, y1)` in 16.16 with
    /// `slope`, its winding turned where the ends go up; `false` for one of
    /// no height.
    fn update_line(&mut self, mut start: (i32, i32), mut end: (i32, i32), slope: i32) -> bool {
        if start.1 > end.1 {
            std::mem::swap(&mut start, &mut end);
            self.winding = -self.winding;
        }
        let width = fixed_to_dot6(end.0 - start.0);
        let height = fixed_to_dot6(end.1 - start.1);
        if height == 0 {
            return false;
        }
        let absolute_slope = fixed_to_dot6(slope).abs();
        self.current_x = start.0;
        self.dx = slope;
        self.upper_x = start.0;
        self.current_y = start.1;
        self.upper_y = start.1;
        self.lower_y = end.1;
        self.dy = inverse_slope((width, height), slope, absolute_slope);
        true
    }

    /// `setQuadratic` of the control points `points`: `None` for a curve
    /// of no height or with a point out of range.
    pub(crate) fn quadratic(points: [(f32, f32); 3]) -> Option<Self> {
        let [mut first, second, mut third] = points.map(to_dot6);
        let mut winding = 1;
        if first?.1 > third?.1 {
            std::mem::swap(&mut first, &mut third);
            winding = -1;
        }
        let ((x0, y0), (x1, y1), (x2, y2)) = (first?, second?, third?);
        if dot6_round(y0) == dot6_round(y2) {
            return None;
        }
        let horizontal = (x1.wrapping_shl(1) - x0 - x2) >> 2;
        let vertical = (y1.wrapping_shl(1) - y0 - y2) >> 2;
        let mut shift = diff_to_shift(horizontal, vertical, ACCURACY);
        if shift == 0 {
            shift = 1;
        } else if shift > MAX_COEFF_SHIFT {
            shift = MAX_COEFF_SHIFT;
        }
        let half_a = dot6_to_fixed_half(x0 - x1 - x1 + x2);
        let half_b = dot6_to_fixed(x1 - x0);
        let delta_x = half_b + (half_a >> shift);
        let second_x = half_a >> (shift - 1);
        let half_a = dot6_to_fixed_half(y0 - y1 - y1 + y2);
        let half_b = dot6_to_fixed(y1 - y0);
        let delta_y = half_b + (half_a >> shift);
        let second_y = half_a >> (shift - 1);
        let point = (
            dot6_to_fixed(x0) >> ACCURACY,
            snap_y(dot6_to_fixed(y0) >> ACCURACY),
        );
        let mut state = Quadratic {
            count: 1 << shift,
            shift: shift - 1,
            point,
            delta: (delta_x >> ACCURACY, delta_y >> ACCURACY),
            second: (second_x >> ACCURACY, second_y >> ACCURACY),
            last: (
                dot6_to_fixed(x2) >> ACCURACY,
                snap_y(dot6_to_fixed(y2) >> ACCURACY),
            ),
            snapped: point,
        };
        let mut edge = Self {
            winding,
            curve: Curve::Line,
            ..Self::tail()
        };
        let success = edge.update_quadratic(&mut state);
        edge.curve = Curve::Quadratic(state);
        success.then_some(edge)
    }

    /// `updateQuadratic`: the next step of `state` that has a height.
    fn update_quadratic(&mut self, state: &mut Quadratic) -> bool {
        let mut success = false;
        let mut count = state.count;
        let (mut old_x, mut old_y) = state.point;
        let (mut delta_x, mut delta_y) = state.delta;
        let shift = state.shift;
        let (mut new_x, mut new_y);
        let mut new_snapped;
        loop {
            let slope;
            count -= 1;
            if count > 0 {
                new_x = old_x + (delta_x >> shift);
                new_y = old_y + (delta_y >> shift);
                let is_steep = (delta_y >> shift).abs() >= FIXED_ONE * 2
                    && (i64::from(delta_y.abs()) << 6) > i64::from(delta_x.abs());
                if is_steep {
                    let difference_y = fixed_to_dot6(new_y - state.snapped.1);
                    slope = quick_slope(fixed_to_dot6(new_x - state.snapped.0), difference_y);
                    let snapped_y = state.last.1.min(round_to_fixed(new_y));
                    new_snapped = (new_x - fixed_multiply(slope, new_y - snapped_y), snapped_y);
                } else {
                    new_snapped = (new_x, state.last.1.min(snap_y(new_y)));
                    let difference_y = fixed_to_dot6(new_snapped.1 - state.snapped.1);
                    slope = quick_slope(fixed_to_dot6(new_x - state.snapped.0), difference_y);
                }
                delta_x += state.second.0;
                delta_y += state.second.1;
            } else {
                new_x = state.last.0;
                new_y = state.last.1;
                new_snapped = (new_x, new_y);
                let difference_y = fixed_to_dot6(new_y - state.snapped.1);
                slope = quick_slope(fixed_to_dot6(new_x - state.snapped.0), difference_y);
            }
            if slope < MAX_S32 {
                success = self.update_line(state.snapped, new_snapped, slope);
            }
            old_x = new_x;
            old_y = new_y;
            if count <= 0 || success {
                break;
            }
        }
        state.point = (new_x, new_y);
        state.delta = (delta_x, delta_y);
        state.snapped = new_snapped;
        state.count = count;
        success
    }

    /// `setCubic` of the control points `points`: `None` for a curve of
    /// no height or with a point out of range.
    pub(crate) fn cubic(points: [(f32, f32); 4]) -> Option<Self> {
        let [mut first, mut second, mut third, mut fourth] = points.map(to_dot6);
        let mut winding = 1;
        if first?.1 > fourth?.1 {
            std::mem::swap(&mut first, &mut fourth);
            std::mem::swap(&mut second, &mut third);
            winding = -1;
        }
        let ((x0, y0), (x1, y1), (x2, y2), (x3, y3)) = (first?, second?, third?, fourth?);
        if dot6_round(y0) == dot6_round(y3) {
            return None;
        }
        let horizontal = cubic_delta_from_line(x0, x1, x2, x3);
        let vertical = cubic_delta_from_line(y0, y1, y2, y3);
        let mut shift = diff_to_shift(horizontal, vertical, 2) + 1;
        if shift > MAX_COEFF_SHIFT {
            shift = MAX_COEFF_SHIFT;
        }
        let mut up_shift = 6;
        let mut down_shift = shift + up_shift - 10;
        if down_shift < 0 {
            down_shift = 0;
            up_shift = 10 - shift;
        }
        let coefficients = |start: i32, near: i32, far: i32, end: i32| {
            let first_term = (3 * (near - start)).wrapping_shl(up_shift.unsigned_abs());
            let second_term =
                (3 * (start - near - near + far)).wrapping_shl(up_shift.unsigned_abs());
            let third_term = (end + 3 * (near - far) - start).wrapping_shl(up_shift.unsigned_abs());
            let delta = first_term + (second_term >> shift) + (third_term >> (2 * shift));
            let triple = (3 * i64::from(third_term)) >> (shift - 1);
            let second = i32::try_from(2 * i64::from(second_term) + triple).unwrap_or(0);
            let third = i32::try_from(triple).unwrap_or(0);
            (delta, second, third)
        };
        let (delta_x, second_x, third_x) = coefficients(x0, x1, x2, x3);
        let (delta_y, second_y, third_y) = coefficients(y0, y1, y2, y3);
        let start_y = snap_y(dot6_to_fixed(y0) >> ACCURACY);
        let mut state = Cubic {
            count: (-1_i32).wrapping_shl(shift.unsigned_abs()),
            shift,
            to_fixed_shift: down_shift,
            point: (dot6_to_fixed(x0) >> ACCURACY, start_y),
            delta: (delta_x >> ACCURACY, delta_y >> ACCURACY),
            second: (second_x >> ACCURACY, second_y >> ACCURACY),
            third: (third_x >> ACCURACY, third_y >> ACCURACY),
            last: (
                dot6_to_fixed(x3) >> ACCURACY,
                snap_y(dot6_to_fixed(y3) >> ACCURACY),
            ),
            snapped_y: start_y,
        };
        let mut edge = Self {
            winding,
            curve: Curve::Line,
            ..Self::tail()
        };
        let success = edge.update_cubic(&mut state);
        edge.curve = Curve::Cubic(state);
        success.then_some(edge)
    }

    /// `updateCubic`: the next step of `state` that has a height.
    fn update_cubic(&mut self, state: &mut Cubic) -> bool {
        let mut success;
        let mut count = state.count;
        let (mut old_x, mut old_y) = state.point;
        let (mut new_x, mut new_y);
        let second_shift = state.shift;
        let first_shift = state.to_fixed_shift;
        loop {
            count += 1;
            if count < 0 {
                new_x = old_x + (state.delta.0 >> first_shift);
                state.delta.0 += state.second.0 >> second_shift;
                state.second.0 += state.third.0;
                new_y = old_y + (state.delta.1 >> first_shift);
                state.delta.1 += state.second.1 >> second_shift;
                state.second.1 += state.third.1;
            } else {
                new_x = state.last.0;
                new_y = state.last.1;
            }
            if new_y < old_y {
                new_y = old_y;
            }
            let mut new_snapped_y = snap_y(new_y);
            if state.last.1 < new_snapped_y {
                new_snapped_y = state.last.1;
                count = 0;
            }
            let height = fixed_to_dot6(new_snapped_y - state.snapped_y);
            let slope = if height == 0 {
                MAX_S32
            } else {
                dot6_divide(fixed_to_dot6(new_x - old_x), height)
            };
            success = self.update_line((old_x, state.snapped_y), (new_x, new_snapped_y), slope);
            old_x = new_x;
            old_y = new_y;
            state.snapped_y = new_snapped_y;
            if count >= 0 || success {
                break;
            }
        }
        state.point = (new_x, new_y);
        state.count = count;
        success
    }

    /// The update of a curve edge whose line ended at its `y` in the walk
    /// of an outline that is not convex (`keepContinuous`, then
    /// `updateCubic` or `updateQuadratic`): `false` where the curve has no
    /// step left, or for a line.
    pub(crate) fn step_curve(&mut self) -> bool {
        match self.curve {
            Curve::Line => false,
            Curve::Quadratic(mut state) => {
                if state.count <= 0 {
                    return false;
                }
                state.snapped = (self.current_x, self.current_y);
                self.curve = Curve::Quadratic(state);
                self.update_curve()
            }
            Curve::Cubic(mut state) => {
                if state.count >= 0 {
                    return false;
                }
                state.point.0 = self.current_x;
                state.snapped_y = self.current_y;
                self.curve = Curve::Cubic(state);
                self.update_curve()
            }
        }
    }

    /// `update`: the next step of a curve edge, `false` where it has none
    /// left (a cubic's count of 0 or more, a quadratic's of 0 or less) or
    /// for a line.
    pub(crate) fn update_curve(&mut self) -> bool {
        match self.curve {
            Curve::Line => false,
            Curve::Quadratic(mut state) => {
                if state.count <= 0 {
                    return false;
                }
                let success = self.update_quadratic(&mut state);
                self.curve = Curve::Quadratic(state);
                success
            }
            Curve::Cubic(mut state) => {
                if state.count >= 0 {
                    return false;
                }
                let success = self.update_cubic(&mut state);
                self.curve = Curve::Cubic(state);
                success
            }
        }
    }

    /// `is_smooth_enough` of a curve edge: its first differences large
    /// against its second and its current rise at least a pixel; `None`
    /// for a line, and for a curve with no step left, which the original
    /// takes as a line (it asks the sign of `fCurveCount`, not the type).
    pub(crate) fn curve_is_smooth(&self) -> Option<bool> {
        match self.curve {
            Curve::Line => None,
            Curve::Cubic(state) if state.count >= 0 => None,
            Curve::Quadratic(state) if state.count <= 0 => None,
            Curve::Cubic(state) => {
                let shift = state.shift;
                Some(
                    state.delta.0.abs() >> 1 >= state.second.0.abs() >> shift
                        && state.delta.1.abs() >> 1 >= state.second.1.abs() >> shift
                        && (state.delta.1 - (state.second.1 >> shift)) >> state.to_fixed_shift
                            >= FIXED_ONE,
                )
            }
            Curve::Quadratic(state) => Some(
                state.delta.0.abs() >> 1 >= state.second.0.abs()
                    && state.delta.1.abs() >> 1 >= state.second.1.abs()
                    && (state.delta.1 - state.second.1) >> state.shift >= FIXED_ONE,
            ),
        }
    }

    /// Whether the edge is a line (`fEdgeType == kLine`).
    pub(crate) const fn is_line(&self) -> bool {
        matches!(self.curve, Curve::Line)
    }
}

/// `cubic_delta_from_line`.
fn cubic_delta_from_line(first: i32, second: i32, third: i32, fourth: i32) -> i32 {
    let one_third = ((first * 8 - second * 15 + 6 * third + fourth) * 19) >> 9;
    let two_thirds = ((first + 6 * second - third * 15 + fourth * 8) * 19) >> 9;
    one_third.abs().max(two_thirds.abs())
}

/// `valid_unit_divide`: `numerator / denominator` where it is in (0, 1).
fn valid_unit_divide(mut numerator: f32, mut denominator: f32) -> Option<f32> {
    if numerator < 0.0 {
        numerator = -numerator;
        denominator = -denominator;
    }
    if denominator == 0.0 || numerator == 0.0 || numerator >= denominator {
        return None;
    }
    let ratio = numerator / denominator;
    if ratio.is_nan() || ratio == 0.0 {
        return None;
    }
    Some(ratio)
}

/// `SkFindUnitQuadRoots`: the roots of `square t² + linear t + constant`
/// in (0, 1), ascending.
#[expect(clippy::float_cmp, reason = "Skia compares the roots exactly")]
pub(crate) fn unit_quadratic_roots(square: f32, linear: f32, constant: f32) -> Vec<f32> {
    if square == 0.0 {
        return valid_unit_divide(-constant, linear).into_iter().collect();
    }
    let discriminant =
        f64::from(linear) * f64::from(linear) - 4.0 * f64::from(square) * f64::from(constant);
    if discriminant < 0.0 {
        return Vec::new();
    }
    let Some(root) = discriminant.sqrt().to_f32() else {
        return Vec::new();
    };
    if !root.is_finite() {
        return Vec::new();
    }
    let quotient = if linear < 0.0 {
        -(linear - root) / 2.0
    } else {
        -(linear + root) / 2.0
    };
    let mut roots: Vec<f32> = valid_unit_divide(quotient, square)
        .into_iter()
        .chain(valid_unit_divide(constant, quotient))
        .collect();
    if let [first, second] = roots.as_mut_slice() {
        if *first > *second {
            std::mem::swap(first, second);
        } else if *first == *second {
            roots.truncate(1);
        }
    }
    roots
}

/// `unchecked_mix`: `(b - a) * t + a`.
pub(crate) fn mix(first: (f32, f32), second: (f32, f32), share: f32) -> (f32, f32) {
    (
        (second.0 - first.0) * share + first.0,
        (second.1 - first.1) * share + first.1,
    )
}

/// `SkChopCubicAt` at one `t`: seven points.
#[expect(clippy::float_cmp, reason = "Skia compares the share exactly")]
pub(crate) fn chop_cubic_at(points: [(f32, f32); 4], share: f32) -> [(f32, f32); 7] {
    let [p0, p1, p2, p3] = points;
    if share == 1.0 {
        return [p0, p1, p2, p3, p3, p3, p3];
    }
    let ab = mix(p0, p1, share);
    let bc = mix(p1, p2, share);
    let cd = mix(p2, p3, share);
    let abc = mix(ab, bc, share);
    let bcd = mix(bc, cd, share);
    let abcd = mix(abc, bcd, share);
    [p0, ab, abc, abcd, bcd, cd, p3]
}

/// `SkChopCubicAt` at two `t`s at once: ten points.
#[expect(clippy::float_cmp, reason = "Skia compares the share exactly")]
fn chop_cubic_at_two(points: [(f32, f32); 4], first: f32, second: f32) -> [(f32, f32); 10] {
    let [p0, p1, p2, p3] = points;
    if second == 1.0 {
        let chopped = chop_cubic_at(points, first);
        let mut ten = [p3; 10];
        ten[..7].copy_from_slice(&chopped);
        return ten;
    }
    let low = chop_cubic_at(points, first);
    let ab = (mix(p0, p1, first), mix(p0, p1, second));
    let bc = (mix(p1, p2, first), mix(p1, p2, second));
    let cd = (mix(p2, p3, first), mix(p2, p3, second));
    let abc = (mix(ab.0, bc.0, first), mix(ab.1, bc.1, second));
    let bcd = (mix(bc.0, cd.0, first), mix(bc.1, cd.1, second));
    let abcd_high = mix(abc.1, bcd.1, second);
    let middle = (mix(abc.0, bcd.0, second), mix(abc.1, bcd.1, first));
    [
        p0, low[1], low[2], low[3], middle.0, middle.1, abcd_high, bcd.1, cd.1, p3,
    ]
}

/// `SkChopCubicAtYExtrema`: the cubic cut where its `y` turns, one to
/// three cubics, the turning points flattened.
pub(crate) fn chop_cubic_at_y_extrema(points: [(f32, f32); 4]) -> Vec<[(f32, f32); 4]> {
    let [p0, p1, p2, p3] = points;
    let square = p3.1 - p0.1 + 3.0 * (p1.1 - p2.1);
    let linear = 2.0 * (p0.1 - p1.1 - p1.1 + p2.1);
    let constant = p1.1 - p0.1;
    let roots = unit_quadratic_roots(square, linear, constant);
    match roots.as_slice() {
        [first, second] => {
            let mut chopped = chop_cubic_at_two(points, *first, *second);
            flatten(&mut chopped, 0);
            flatten(&mut chopped, 3);
            vec![
                [chopped[0], chopped[1], chopped[2], chopped[3]],
                [chopped[3], chopped[4], chopped[5], chopped[6]],
                [chopped[6], chopped[7], chopped[8], chopped[9]],
            ]
        }
        [only] => {
            let chopped = chop_cubic_at(points, *only);
            let mut ten = [chopped[6]; 10];
            ten[..7].copy_from_slice(&chopped);
            flatten(&mut ten, 0);
            vec![
                [ten[0], ten[1], ten[2], ten[3]],
                [ten[3], ten[4], ten[5], ten[6]],
            ]
        }
        _ => vec![points],
    }
}

/// `flatten_double_cubic_extrema` at `start`: the `y` of points 1 and 5
/// after it take point 3's.
fn flatten(points: &mut [(f32, f32); 10], start: usize) {
    let level = points.get(start + 3).map(|point| point.1);
    if let Some(level) = level {
        for at in [start + 2, start + 4] {
            if let Some(point) = points.get_mut(at) {
                point.1 = level;
            }
        }
    }
}

/// `SkChopQuadAtYExtrema`: the quadratic cut where its `y` turns, one or
/// two quadratics; one that cannot be cut is made monotonic.
pub(crate) fn chop_quadratic_at_y_extrema(points: [(f32, f32); 3]) -> Vec<[(f32, f32); 3]> {
    let [p0, p1, p2] = points;
    let (first, mut middle_y, last) = (p0.1, p1.1, p2.1);
    let (rise, mut fall) = (first - middle_y, middle_y - last);
    if rise < 0.0 {
        fall = -fall;
    }
    let is_not_monotonic = rise == 0.0 || fall < 0.0;
    if is_not_monotonic {
        if let Some(share) = valid_unit_divide(first - middle_y, first - middle_y - middle_y + last)
        {
            let first = mix(p0, p1, share);
            let second = mix(p1, p2, share);
            let middle = mix(first, second, share);
            let level = middle.1;
            return vec![
                [p0, (first.0, level), middle],
                [middle, (second.0, level), p2],
            ];
        }
        let nearer = if (first - middle_y).abs() < (middle_y - last).abs() {
            first
        } else {
            last
        };
        middle_y = nearer;
    }
    vec![[(p0.0, first), (p1.0, middle_y), (p2.0, last)]]
}
