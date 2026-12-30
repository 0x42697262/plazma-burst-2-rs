//! The edge clipper of a path that is not within its clip
//! (`SkEdgeClipper`): a line goes through the line clipper; a curve is cut
//! where its `y` turns, then where its `x` turns, and each part, monotonic
//! on both axes, is cut to the clip's top and bottom, then to its sides:
//! a part beyond the left side becomes a vertical line on it, one beyond
//! the right side a vertical line on it too, or nothing where the outline
//! may be culled to the right (it is not convex). A cubic is cut at a
//! side by the root of its polynomial in double precision (`SkCubics`,
//! with a binary search where that root is not accurate), or at the
//! parameter a halving search finds nearest.
use crate::desktop::game::display::sampling::coverage::curves::{
    chop_cubic_at, chop_cubic_at_y_extrema, chop_quadratic_at_y_extrema, mix, unit_quadratic_roots,
};
use crate::desktop::game::display::sampling::coverage::{Segment, Shape, clip_line};

/// A clip `(left, top, right, bottom)`.
type ClipRectangle = (f32, f32, f32, f32);

/// The largest coordinate whose cubic is clipped as a cubic
/// (`too_big_for_reliable_float_math`), `1 << 22`.
const RELIABLE_LIMIT: f32 = 4_194_304.0;

/// How near a cubic's value at a root must be to the axis
/// (`close_enough_to_zero`).
const ROOT_TOLERANCE: f64 = 0.000_01;

/// How near a value must be to zero to end the binary search
/// (`approximately_zero`).
const SEARCH_TOLERANCE: f64 = 0.000_000_01;

/// The binary search's steps at most.
const SEARCH_STEPS: u32 = 1000;

/// How near a value must come to the target to end the halving search
/// (`mono_cubic_closestT`).
const CLOSEST_TOLERANCE: f32 = 0.25;

/// The ratio of `A` to `B` below which a cubic is solved as a quadratic.
const QUADRATIC_RATIO: f64 = 1.0e-7;

/// The ratio of `B` to `A` from which a quadratic is solved as a line.
const LINEAR_RATIO: f64 = 1.0e16;

/// The distance past 0 and 1 a root may lie and be taken as them.
const ROOT_SLACK: f64 = 0.000_05;

/// `sk_doubles_nearly_equal_ulps`' default units in the last place.
const NEARLY_EQUAL_ULPS: f64 = 16.0;

/// One clipped part.
type Parts = Vec<Segment>;

/// `SkEdgeClipper::ClipPath` of one segment: the parts within `clip`.
pub(crate) fn clip_segment(segment: &Segment, clip: ClipRectangle, shape: Shape) -> Parts {
    let mut parts = Vec::new();
    match segment {
        Segment::Line([start, end]) => {
            let points = clip_line((*start, *end), clip, shape);
            for pair in points.windows(2) {
                if let [first, second] = pair {
                    parts.push(Segment::Line([*first, *second]));
                }
            }
        }
        Segment::Quadratic(points) => clip_quadratic(*points, clip, shape, &mut parts),
        Segment::Cubic(points) => clip_cubic(*points, clip, shape, &mut parts),
    }
    parts
}

/// `quick_reject`: the bounds wholly above or below the clip.
fn is_rejected(points: &[(f32, f32)], clip: ClipRectangle) -> bool {
    let (top, bottom) = bounds_y(points);
    top >= clip.3 || bottom <= clip.1
}

/// The top and bottom of `points` (`SkRect::BoundsOrEmpty`).
fn bounds_y(points: &[(f32, f32)]) -> (f32, f32) {
    points.iter().fold(
        (f32::INFINITY, f32::NEG_INFINITY),
        |(top, bottom), point| (top.min(point.1), bottom.max(point.1)),
    )
}

/// `(y, x)` for `(x, y)`.
fn swapped(point: (f32, f32)) -> (f32, f32) {
    (point.1, point.0)
}

/// `SkChopQuadAtXExtrema`: the axes swapped around the `y` chop, whose
/// steps are the same on the other axis.
fn chop_quadratic_at_x_extrema(points: [(f32, f32); 3]) -> Vec<[(f32, f32); 3]> {
    chop_quadratic_at_y_extrema(points.map(swapped))
        .into_iter()
        .map(|part| part.map(swapped))
        .collect()
}

/// `SkChopCubicAtXExtrema`, as [`chop_quadratic_at_x_extrema`].
fn chop_cubic_at_x_extrema(points: [(f32, f32); 4]) -> Vec<[(f32, f32); 4]> {
    chop_cubic_at_y_extrema(points.map(swapped))
        .into_iter()
        .map(|part| part.map(swapped))
        .collect()
}

/// `sort_increasing_Y`: the points in increasing `y`, and whether they
/// were reversed.
fn sort_increasing_y<const COUNT: usize>(
    points: [(f32, f32); COUNT],
) -> ([(f32, f32); COUNT], bool) {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return (points, false);
    };
    if first.1 > last.1 {
        let mut reversed = points;
        reversed.reverse();
        return (reversed, true);
    }
    (points, false)
}

/// `appendVLine`.
fn vertical_line(parts: &mut Parts, horizontal: f32, (top, bottom): (f32, f32), reverse: bool) {
    let (first, second) = if reverse {
        (bottom, top)
    } else {
        (top, bottom)
    };
    parts.push(Segment::Line([(horizontal, first), (horizontal, second)]));
}

/// `appendQuad`.
fn append_quadratic(parts: &mut Parts, points: [(f32, f32); 3], reverse: bool) {
    let [first, middle, last] = points;
    let ordered = if reverse {
        [last, middle, first]
    } else {
        [first, middle, last]
    };
    parts.push(Segment::Quadratic(ordered));
}

/// `appendCubic`.
fn append_cubic(parts: &mut Parts, points: [(f32, f32); 4], reverse: bool) {
    let mut ordered = points;
    if reverse {
        ordered.reverse();
    }
    parts.push(Segment::Cubic(ordered));
}

/// `SkEdgeClipper::clipQuad`.
fn clip_quadratic(points: [(f32, f32); 3], clip: ClipRectangle, shape: Shape, parts: &mut Parts) {
    if is_rejected(&points, clip) {
        return;
    }
    for monotonic_y in chop_quadratic_at_y_extrema(points) {
        for monotonic in chop_quadratic_at_x_extrema(monotonic_y) {
            clip_monotonic_quadratic(monotonic, clip, shape, parts);
        }
    }
}

/// `chopMonoQuadAt`: the parameter where the coordinates `values` reach
/// `target`.
fn chop_monotonic_quadratic_at(values: [f32; 3], target: f32) -> Option<f32> {
    let [first, second, third] = values;
    let square = first - second - second + third;
    let linear = 2.0 * (second - first);
    let constant = first - target;
    unit_quadratic_roots(square, linear, constant)
        .first()
        .copied()
}

/// `SkChopQuadAt`: five points.
fn chop_quadratic_at(points: [(f32, f32); 3], share: f32) -> [(f32, f32); 5] {
    let [first, middle, last] = points;
    let near = mix(first, middle, share);
    let far = mix(middle, last, share);
    [first, near, mix(near, far, share), far, last]
}

/// `chop_quad_in_Y`.
fn chop_quadratic_in_y(points: &mut [(f32, f32); 3], clip: ClipRectangle) {
    if points[0].1 < clip.1 {
        match chop_monotonic_quadratic_at(points.map(|point| point.1), clip.1) {
            Some(share) => {
                let mut chopped = chop_quadratic_at(*points, share);
                chopped[2].1 = clip.1;
                chopped[3].1 = chopped[3].1.max(clip.1);
                points[0] = chopped[2];
                points[1] = chopped[3];
            }
            None => {
                for point in points.iter_mut() {
                    if point.1 < clip.1 {
                        point.1 = clip.1;
                    }
                }
            }
        }
    }
    if points[2].1 > clip.3 {
        match chop_monotonic_quadratic_at(points.map(|point| point.1), clip.3) {
            Some(share) => {
                let mut chopped = chop_quadratic_at(*points, share);
                chopped[1].1 = chopped[1].1.min(clip.3);
                chopped[2].1 = clip.3;
                points[1] = chopped[1];
                points[2] = chopped[2];
            }
            None => {
                for point in points.iter_mut() {
                    if point.1 > clip.3 {
                        point.1 = clip.3;
                    }
                }
            }
        }
    }
}

/// `SkEdgeClipper::clipMonoQuad`.
fn clip_monotonic_quadratic(
    source: [(f32, f32); 3],
    clip: ClipRectangle,
    shape: Shape,
    parts: &mut Parts,
) {
    let (mut points, mut reverse) = sort_increasing_y(source);
    if points[2].1 <= clip.1 || points[0].1 >= clip.3 {
        return;
    }
    chop_quadratic_in_y(&mut points, clip);
    if points[0].0 > points[2].0 {
        points.swap(0, 2);
        reverse = !reverse;
    }
    if points[2].0 <= clip.0 {
        vertical_line(parts, clip.0, (points[0].1, points[2].1), reverse);
        return;
    }
    if points[0].0 >= clip.2 {
        if shape == Shape::Convex {
            vertical_line(parts, clip.2, (points[0].1, points[2].1), reverse);
        }
        return;
    }
    if points[0].0 < clip.0 {
        let Some(left_share) = chop_monotonic_quadratic_at(points.map(|point| point.0), clip.0)
        else {
            vertical_line(parts, clip.0, (points[0].1, points[2].1), reverse);
            return;
        };
        let mut chopped = chop_quadratic_at(points, left_share);
        vertical_line(parts, clip.0, (chopped[0].1, chopped[2].1), reverse);
        chopped[2].0 = clip.0;
        chopped[3].0 = chopped[3].0.max(clip.0);
        points[0] = chopped[2];
        points[1] = chopped[3];
    }
    if points[2].0 > clip.2 {
        if let Some(right_share) = chop_monotonic_quadratic_at(points.map(|point| point.0), clip.2)
        {
            let mut chopped = chop_quadratic_at(points, right_share);
            chopped[1].0 = chopped[1].0.min(clip.2);
            chopped[2].0 = clip.2;
            append_quadratic(parts, [chopped[0], chopped[1], chopped[2]], reverse);
            vertical_line(parts, clip.2, (chopped[2].1, chopped[4].1), reverse);
        } else {
            points[1].0 = points[1].0.min(clip.2);
            points[2].0 = points[2].0.min(clip.2);
            append_quadratic(parts, points, reverse);
        }
    } else {
        append_quadratic(parts, points, reverse);
    }
}

/// `SkEdgeClipper::clipCubic`.
fn clip_cubic(points: [(f32, f32); 4], clip: ClipRectangle, shape: Shape, parts: &mut Parts) {
    let (top, bottom) = bounds_y(&points);
    if !(bottom > clip.1 && top < clip.3) {
        return;
    }
    let (left, right) = points.iter().fold(
        (f32::INFINITY, f32::NEG_INFINITY),
        |(left, right), point| (left.min(point.0), right.max(point.0)),
    );
    let is_too_big = left < -RELIABLE_LIMIT
        || top < -RELIABLE_LIMIT
        || right > RELIABLE_LIMIT
        || bottom > RELIABLE_LIMIT;
    if is_too_big {
        parts.extend(clip_segment(
            &Segment::Line([points[0], points[3]]),
            clip,
            shape,
        ));
        return;
    }
    for monotonic_y in chop_cubic_at_y_extrema(points) {
        for monotonic in chop_cubic_at_x_extrema(monotonic_y) {
            clip_monotonic_cubic(monotonic, clip, shape, parts);
        }
    }
}

/// `mono_cubic_closestT`: the parameter whose coordinate is nearest `x`
/// by halving steps from 0.5.
#[expect(clippy::float_cmp, reason = "Skia compares the parameters exactly")]
fn closest_share(values: [f32; 4], target: f32) -> f32 {
    let mut share = 0.5_f32;
    let mut best = share;
    let mut step = 0.25_f32;
    let start = values[0];
    let cubic = values[3] + 3.0 * (values[1] - values[2]) - start;
    let square = 3.0 * (values[2] - values[1] - values[1] + start);
    let linear = 3.0 * (values[1] - start);
    let goal = target - start;
    let mut closest = f32::MAX;
    loop {
        let place = ((cubic * share + square) * share + linear) * share;
        let distance = (place - goal).abs();
        if closest > distance {
            closest = distance;
            best = share;
        }
        let last = share;
        if place < goal {
            share += step;
        } else {
            share -= step;
        }
        step *= 0.5;
        if !(closest > CLOSEST_TOLERANCE && last != share) {
            break;
        }
    }
    best
}

/// `sk_double_nearly_zero`.
fn nearly_zero(value: f64) -> bool {
    value == 0.0 || value.abs() < f64::from(f32::EPSILON)
}

/// The power of two of `value`'s exponent, 0 for a subnormal, infinite
/// for a value that is not finite (`magnitude`).
fn magnitude(value: f64) -> f64 {
    let exponent = value.to_bits() & 0x7FF0_0000_0000_0000;
    f64::from_bits(exponent)
}

/// `sk_doubles_nearly_equal_ulps` within 16 units in the last place.
#[expect(clippy::float_cmp, reason = "Skia compares exactly first")]
fn nearly_equal_ulps(first: f64, second: f64) -> bool {
    let largest = magnitude(first)
        .max(f64::MIN_POSITIVE)
        .max(magnitude(second));
    let tolerance = largest * (f64::EPSILON * (NEARLY_EQUAL_ULPS + 1.0));
    first == second || (second - first).abs() < tolerance
}

/// `nearly_equal` of the cubic roots.
fn nearly_equal(first: f64, second: f64) -> bool {
    if nearly_zero(first) {
        return nearly_zero(second);
    }
    nearly_equal_ulps(first, second)
}

/// `SkQuads::Discriminant` of `a x² - 2 b x + c`.
fn discriminant(square: f64, half: f64, constant: f64) -> f64 {
    let half_squared = half * half;
    let product = square * constant;
    let rough = half_squared - product;
    if 3.0 * rough.abs() >= half_squared + product {
        return rough;
    }
    let half_error = half.mul_add(half, -half_squared);
    let product_error = square.mul_add(constant, -product);
    (half_squared - product) + (half_error - product_error)
}

/// `zero_if_tiny`.
fn zero_if_tiny(value: f64) -> f64 {
    if nearly_zero(value) {
        0.0
    } else {
        value
    }
}

/// `SkQuads::RootsReal`: the real roots of `a t² + b t + c`.
fn quadratic_roots(square: f64, linear: f64, constant: f64) -> Vec<f64> {
    let is_linear = square == 0.0 || (linear / square).abs() >= LINEAR_RATIO;
    if is_linear {
        if nearly_zero(linear) {
            if nearly_zero(constant) {
                return vec![0.0];
            }
            return Vec::new();
        }
        let root = -constant / linear;
        if !root.is_finite() {
            return Vec::new();
        }
        return vec![root];
    }
    let half = -0.5 * linear;
    let found = discriminant(square, half, constant);
    if !found.is_finite() || found < 0.0 {
        return Vec::new();
    }
    let (first, second) = if found == 0.0 {
        (half / square, half / square)
    } else {
        let root = found.sqrt();
        let sum = if half > 0.0 {
            half + root
        } else {
            half - root
        };
        (sum / square, constant / sum)
    };
    let mut roots: Vec<f64> = [zero_if_tiny(first), zero_if_tiny(second)]
        .into_iter()
        .filter(|root| root.is_finite())
        .collect();
    if let [one, other] = roots.as_slice()
        && nearly_equal_ulps(*one, *other)
    {
        roots.truncate(1);
    }
    roots
}

/// `SkCubics::RootsReal`: the real roots of `a t³ + b t² + c t + d`.
fn cubic_roots(cubic: f64, square: f64, linear: f64, constant: f64) -> Vec<f64> {
    let is_quadratic = if nearly_zero(square) {
        nearly_zero(cubic)
    } else {
        (cubic / square).abs() < QUADRATIC_RATIO
    };
    if is_quadratic {
        return quadratic_roots(square, linear, constant);
    }
    if nearly_zero(constant) {
        let mut roots = quadratic_roots(cubic, square, linear);
        if roots.iter().any(|root| nearly_zero(*root)) {
            return roots;
        }
        roots.push(0.0);
        return roots;
    }
    if nearly_zero(cubic + square + linear + constant) {
        let mut roots = quadratic_roots(cubic, cubic + square, -constant);
        if roots.iter().any(|root| nearly_equal_ulps(*root, 1.0)) {
            return roots;
        }
        roots.push(1.0);
        return roots;
    }
    let inverse = 1.0 / cubic;
    let (first, second, third) = (square * inverse, linear * inverse, constant * inverse);
    let first_squared = first * first;
    let quotient_q = (first_squared - second * 3.0) / 9.0;
    let quotient_r = (2.0 * first_squared * first - 9.0 * first * second + 27.0 * third) / 54.0;
    let r_squared = quotient_r * quotient_r;
    let q_cubed = quotient_q * quotient_q * quotient_q;
    let difference = r_squared - q_cubed;
    if !difference.is_finite() {
        return Vec::new();
    }
    let third_of_first = first / 3.0;
    let mut roots = Vec::new();
    if difference < 0.0 {
        let theta = (quotient_r / q_cubed.sqrt()).clamp(-1.0, 1.0).acos();
        let scale = -2.0 * quotient_q.sqrt();
        let first_root = scale * (theta / 3.0).cos() - third_of_first;
        roots.push(first_root);
        let second_root =
            scale * ((theta + 2.0 * core::f64::consts::PI) / 3.0).cos() - third_of_first;
        if !nearly_equal(first_root, second_root) {
            roots.push(second_root);
        }
        let third_root =
            scale * ((theta - 2.0 * core::f64::consts::PI) / 3.0).cos() - third_of_first;
        let is_new = !nearly_equal(first_root, third_root)
            && (roots.len() == 1
                || roots
                    .get(1)
                    .is_some_and(|kept| !nearly_equal(*kept, third_root)));
        if is_new {
            roots.push(third_root);
        }
    } else {
        let mut value = (quotient_r.abs() + difference.sqrt()).cbrt();
        if quotient_r > 0.0 {
            value = -value;
        }
        if !nearly_zero(value) {
            value += quotient_q / value;
        }
        let first_root = value - third_of_first;
        roots.push(first_root);
        if !nearly_zero(r_squared) && nearly_equal_ulps(r_squared, q_cubed) {
            let double_root = -value / 2.0 - third_of_first;
            if !nearly_equal(first_root, double_root) {
                roots.push(double_root);
            }
        }
    }
    roots
}

/// `value` added to `found` unless it is already there.
fn push_absent(found: &mut Vec<f64>, value: f64, is_present: bool) {
    if !is_present {
        found.push(value);
    }
}

/// `SkCubics::RootsValidT`: the roots in `[0, 1]`, those just past either
/// end taken as it.
fn cubic_roots_in_unit(cubic: f64, square: f64, linear: f64, constant: f64) -> Vec<f64> {
    let mut found: Vec<f64> = Vec::new();
    for root in cubic_roots(cubic, square, linear, constant) {
        let is_one = root <= 1.0 + ROOT_SLACK && (root >= 1.0 || nearly_equal_ulps(root, 1.0));
        let is_zero = root >= -ROOT_SLACK && (root <= 0.0 || nearly_zero(root));
        let has_one = found
            .iter()
            .take(2)
            .any(|kept| nearly_equal_ulps(*kept, 1.0));
        let has_zero = found.iter().take(2).any(|kept| nearly_zero(*kept));
        if is_one {
            push_absent(&mut found, 1.0, has_one);
        } else if is_zero {
            push_absent(&mut found, 0.0, has_zero);
        } else if root > 0.0 && root < 1.0 {
            found.push(root);
        }
    }
    found
}

/// `SkCubics::EvalAt`.
fn evaluate(cubic: f64, square: f64, linear: f64, constant: f64, share: f64) -> f64 {
    share.mul_add(
        share.mul_add(share.mul_add(cubic, square), linear),
        constant,
    )
}

/// `binary_search` of a root between `start` and `stop`, `-1` for none.
fn binary_search(coefficients: [f64; 4], mut start: f64, mut stop: f64) -> f64 {
    let [cubic, square, linear, constant] = coefficients;
    let left = evaluate(cubic, square, linear, constant, start);
    if left.abs() < SEARCH_TOLERANCE {
        return start;
    }
    let right = evaluate(cubic, square, linear, constant, stop);
    if !left.is_finite() || !right.is_finite() {
        return -1.0;
    }
    if (left > 0.0 && right > 0.0) || (left < 0.0 && right < 0.0) {
        return -1.0;
    }
    for _ in 0..SEARCH_STEPS {
        let middle = f64::midpoint(start, stop);
        let current = evaluate(cubic, square, linear, constant, middle);
        if current.abs() < SEARCH_TOLERANCE {
            return middle;
        }
        if (current < 0.0 && left < 0.0) || (current > 0.0 && left > 0.0) {
            start = middle;
        } else {
            stop = middle;
        }
    }
    -1.0
}

/// `SkCubics::BinarySearchRootsValidT`.
fn searched_roots(coefficients: [f64; 4]) -> Vec<f64> {
    if coefficients.iter().any(|value| !value.is_finite()) {
        return Vec::new();
    }
    let [cubic, square, linear, _] = coefficients;
    let extrema: Vec<f64> = quadratic_roots(3.0 * cubic, 2.0 * square, linear)
        .into_iter()
        .filter(|root| *root >= 0.0 && *root <= 1.0)
        .collect();
    let regions: Vec<f64> = match extrema.as_slice() {
        [only] => vec![0.0, *only, 1.0],
        [first, second] => vec![0.0, first.min(*second), first.max(*second), 1.0],
        _ => vec![0.0, 1.0],
    };
    let mut found: Vec<f64> = Vec::new();
    for pair in regions.windows(2) {
        let [low, high] = pair else {
            continue;
        };
        let root = binary_search(coefficients, *low, *high);
        if root >= 0.0 {
            let is_new = found
                .iter()
                .take(2)
                .all(|kept| (kept - root).abs() >= SEARCH_TOLERANCE);
            if is_new {
                found.push(root);
            }
        }
    }
    found
}

/// `first_axis_intersection`: the first accurate parameter where the
/// cubic's coordinates `values` reach `target`.
fn first_axis_intersection(values: [f64; 4], target: f64) -> Option<f64> {
    let [p0, p1, p2, p3] = values;
    let coefficients = [
        -p0 + 3.0 * p1 - 3.0 * p2 + p3,
        3.0 * p0 - 6.0 * p1 + 3.0 * p2,
        -3.0 * p0 + 3.0 * p1,
        p0 - target,
    ];
    let [cubic, square, linear, constant] = coefficients;
    let accurate =
        |root: &f64| evaluate(cubic, square, linear, constant, *root).abs() < ROOT_TOLERANCE;
    let roots = cubic_roots_in_unit(cubic, square, linear, constant);
    if roots.is_empty() {
        return None;
    }
    if let Some(root) = roots.iter().find(|root| accurate(root)) {
        return Some(*root);
    }
    searched_roots(coefficients).into_iter().find(accurate)
}

/// `SkBezierCubic::Subdivide` at `share` in double precision, stored in
/// single precision.
fn subdivide(points: [(f32, f32); 4], share: f64) -> [(f32, f32); 7] {
    let interpolate = |first: f64, second: f64| first + (second - first) * share;
    let wide = points.map(|(horizontal, vertical)| (f64::from(horizontal), f64::from(vertical)));
    let between = |first: (f64, f64), second: (f64, f64)| {
        (
            interpolate(first.0, second.0),
            interpolate(first.1, second.1),
        )
    };
    let p01 = between(wide[0], wide[1]);
    let p12 = between(wide[1], wide[2]);
    let p23 = between(wide[2], wide[3]);
    let left = between(p01, p12);
    let right = between(p12, p23);
    let middle = between(left, right);
    let narrow = |point: (f64, f64)| {
        (
            num_traits::ToPrimitive::to_f32(&point.0).unwrap_or(f32::NAN),
            num_traits::ToPrimitive::to_f32(&point.1).unwrap_or(f32::NAN),
        )
    };
    [
        narrow(wide[0]),
        narrow(p01),
        narrow(left),
        narrow(middle),
        narrow(right),
        narrow(p23),
        narrow(wide[3]),
    ]
}

/// The axis a cubic is cut across.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    /// At an `x`.
    Horizontal,
    /// At a `y`.
    Vertical,
}

/// `chop_mono_cubic_at_y` and `chop_mono_cubic_at_x`: `SkChopMonoCubicAt*`,
/// or the chop at the nearest parameter.
fn chop_monotonic_cubic(points: [(f32, f32); 4], axis: Axis, target: f32) -> [(f32, f32); 7] {
    let values = match axis {
        Axis::Horizontal => points.map(|point| point.0),
        Axis::Vertical => points.map(|point| point.1),
    };
    if let Some(share) = first_axis_intersection(values.map(f64::from), f64::from(target)) {
        return subdivide(points, share);
    }
    chop_cubic_at(points, closest_share(values, target))
}

/// `chop_cubic_in_Y`.
fn chop_cubic_in_y(points: &mut [(f32, f32); 4], clip: ClipRectangle) {
    if points[0].1 < clip.1 {
        let mut chopped = chop_monotonic_cubic(*points, Axis::Vertical, clip.1);
        if chopped[3].1 < clip.1 && chopped[4].1 < clip.1 && chopped[5].1 < clip.1 {
            let guess = [chopped[3], chopped[4], chopped[5], chopped[6]];
            chopped = chop_monotonic_cubic(guess, Axis::Vertical, clip.1);
        }
        chopped[3].1 = clip.1;
        chopped[4].1 = chopped[4].1.max(clip.1);
        points[0] = chopped[3];
        points[1] = chopped[4];
        points[2] = chopped[5];
    }
    if points[3].1 > clip.3 {
        let mut chopped = chop_monotonic_cubic(*points, Axis::Vertical, clip.3);
        chopped[3].1 = clip.3;
        chopped[2].1 = chopped[2].1.min(clip.3);
        points[1] = chopped[1];
        points[2] = chopped[2];
        points[3] = chopped[3];
    }
}

/// `SkEdgeClipper::clipMonoCubic`.
fn clip_monotonic_cubic(
    source: [(f32, f32); 4],
    clip: ClipRectangle,
    shape: Shape,
    parts: &mut Parts,
) {
    let (mut points, mut reverse) = sort_increasing_y(source);
    if points[3].1 <= clip.1 || points[0].1 >= clip.3 {
        return;
    }
    chop_cubic_in_y(&mut points, clip);
    if points[0].0 > points[3].0 {
        points.swap(0, 3);
        points.swap(1, 2);
        reverse = !reverse;
    }
    if points[3].0 <= clip.0 {
        vertical_line(parts, clip.0, (points[0].1, points[3].1), reverse);
        return;
    }
    if points[0].0 >= clip.2 {
        if shape == Shape::Convex {
            vertical_line(parts, clip.2, (points[0].1, points[3].1), reverse);
        }
        return;
    }
    if points[0].0 < clip.0 {
        let mut chopped = chop_monotonic_cubic(points, Axis::Horizontal, clip.0);
        vertical_line(parts, clip.0, (chopped[0].1, chopped[3].1), reverse);
        chopped[3].0 = clip.0;
        chopped[4].0 = chopped[4].0.max(clip.0);
        points[0] = chopped[3];
        points[1] = chopped[4];
        points[2] = chopped[5];
    }
    if points[3].0 > clip.2 {
        let mut chopped = chop_monotonic_cubic(points, Axis::Horizontal, clip.2);
        chopped[3].0 = clip.2;
        chopped[2].0 = chopped[2].0.min(clip.2);
        append_cubic(
            parts,
            [chopped[0], chopped[1], chopped[2], chopped[3]],
            reverse,
        );
        vertical_line(parts, clip.2, (chopped[3].1, chopped[6].1), reverse);
    } else {
        append_cubic(parts, points, reverse);
    }
}
