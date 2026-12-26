//! Correctly rounded arc sine and arc cosine, as the pinned browser
//! gives them (crates/js_number/tests/fixtures/browser-asin-acos.txt): the
//! libm result, within one unit in the last place, moves to the neighbor
//! whose rounding interval holds the exact value. The test of each
//! interval's bound evaluates the sine or cosine of the bound, which is
//! halfway between two binary64 values, as a series in double-double
//! arithmetic ([`crate::angle::Pair`]), with an absolute error below
//! 2^-100; an input whose exact result lies closer than that to a bound is
//! rounded by that sum.
use crate::angle::Pair;

/// The NaN the pinned browser gives outside [-1, 1]; a NaN comes back as
/// it came.
const DOMAIN_NAN: u64 = 0x7FF8_0000_0000_0000;

/// Below this magnitude the arc sine of a value rounds to the value
/// itself: `x^3/6` is below half a unit in its last place.
const TINY: f64 = 1.0 / 67_108_864.0;

/// The terms of each series: at the largest bound, pi, the first left
/// out is below 2^-100.
const TERMS: u32 = 40;

/// The most steps from the libm result to the correctly rounded one.
const MOST_STEPS: u32 = 4;

/// From the cosine to `1 - cos` at and above this value, so that the
/// comparison keeps its relative precision near zero angles.
const VERSINE_FROM: f64 = 0.5;

/// A value of magnitude one.
const ONE: f64 = 1.0;

/// `sin(angle)` as a double-double.
fn sine(angle: Pair) -> Pair {
    let square = angle.mul(angle).neg();
    let mut term = angle;
    let mut sum = angle;
    for index in 1..TERMS {
        let divisor = f64::from(2 * index) * f64::from(2 * index + 1);
        term = term.mul(square).div(Pair(divisor, 0.0));
        sum = sum.add(term);
    }
    sum
}

/// `1 - cos(angle)` as a double-double, summed from its first term.
fn versine(angle: Pair) -> Pair {
    let square = angle.mul(angle);
    let mut term = square.div(Pair(2.0, 0.0));
    let mut sum = term;
    for index in 2..TERMS {
        let divisor = f64::from(2 * index - 1) * f64::from(2 * index);
        term = term.mul(square.neg()).div(Pair(divisor, 0.0));
        sum = sum.add(term);
    }
    sum
}

/// Whether `target` is above the double-double `value`.
fn is_above(target: f64, value: Pair) -> bool {
    let difference = Pair::sum(target, -value.0).add(Pair(-value.1, 0.0));
    if difference.0 == 0.0 {
        return difference.1 > 0.0;
    }
    difference.0 > 0.0
}

/// The binary64 value whose rounding interval holds the angle at which the
/// increasing function `measure` reaches `target`, from `guess`.
fn nearest(guess: f64, target: f64, measure: impl Fn(Pair) -> Pair) -> f64 {
    let mut value = guess;
    for _ in 0..MOST_STEPS {
        let above = value.next_up();
        let below = value.next_down();
        let upper = Pair(value, (above - value) / 2.0);
        let lower = Pair(value, (below - value) / 2.0);
        if is_above(target, measure(upper)) {
            value = above;
        } else if !is_above(target, measure(lower)) {
            value = below;
        } else {
            return value;
        }
    }
    value
}

/// `Math.asin` of the pinned browser.
pub(crate) fn asin(sine_value: f64) -> f64 {
    let size = sine_value.abs();
    if sine_value.is_nan() {
        return sine_value;
    }
    if size > ONE {
        return f64::from_bits(DOMAIN_NAN);
    }
    if size < TINY || size == ONE {
        return libm::asin(sine_value);
    }
    let angle = nearest(libm::asin(size), size, sine);
    if sine_value < 0.0 {
        -angle
    } else {
        angle
    }
}

/// `Math.acos` of the pinned browser.
pub(crate) fn acos(cosine_value: f64) -> f64 {
    if cosine_value.is_nan() {
        return cosine_value;
    }
    if cosine_value.abs() > ONE {
        return f64::from_bits(DOMAIN_NAN);
    }
    if cosine_value.abs() == ONE {
        return libm::acos(cosine_value);
    }
    let guess = libm::acos(cosine_value);
    if cosine_value >= VERSINE_FROM {
        return nearest(guess, ONE - cosine_value, versine);
    }
    nearest(guess, -cosine_value, |angle| {
        versine(angle).add(Pair(-ONE, 0.0))
    })
}
