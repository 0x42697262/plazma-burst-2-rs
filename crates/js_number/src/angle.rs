//! Double-double arithmetic and the correctly rounded sine, cosine and arc
//! tangent of two values the pinned browser gives (its results in
//! crates/js_number/tests/fixtures/browser-math.txt). A rounded quotient
//! followed by atan and subtraction from pi loses a bit on the second
//! sample in the pointer replay.
use core::f64::consts::PI;

/// High part and rounding residual of a finite value.
#[derive(Clone, Copy)]
pub(crate) struct Pair(pub(crate) f64, pub(crate) f64);

/// Nearest binary64 value of pi minus its high part, stored by bits.
const CIRCLE_HALF: Pair = Pair(PI, f64::from_bits(0x3ca1_a626_3314_5c07));
const HALF: f64 = 0.5;
const QUARTER: f64 = 0.25;
/// At reduced magnitudes up to one half, the omitted term is below 2^-100.
const TERMS: u32 = 50;

impl Pair {
    pub(crate) fn sum(left: f64, right: f64) -> Self {
        let high = left + right;
        let part = high - left;
        Self(high, (left - (high - part)) + (right - part))
    }
    pub(crate) fn add(self, other: Self) -> Self {
        let total = Self::sum(self.0, other.0);
        Self::sum(total.0, total.1 + (self.1 + other.1))
    }
    pub(crate) fn neg(self) -> Self {
        Self(-self.0, -self.1)
    }
    pub(crate) fn mul(self, other: Self) -> Self {
        let high = self.0 * other.0;
        let low = libm::fma(self.0, other.0, -high);
        Self::sum(high, low + (self.0 * other.1 + self.1 * other.0))
    }
    pub(crate) fn div(self, other: Self) -> Self {
        let high = self.0 / other.0;
        let residual = libm::fma(-high, other.0, self.0) + (self.1 - high * other.1);
        Self::sum(high, residual / other.0)
    }
    pub(crate) fn scale(self, factor: f64) -> Self {
        Self(self.0 * factor, self.1 * factor)
    }
    fn series(self) -> Self {
        let ratio = self.mul(self).neg();
        let mut power = self;
        let mut result = self;
        for index in 1..TERMS {
            power = power.mul(ratio);
            result = result.add(power.div(Self(f64::from(index * 2 + 1), 0.)));
        }
        result
    }
}

/// The NaN the pinned browser gives for an undefined angle.
const ANGLE_NAN: u64 = 0x7FF8_0000_0000_0000;

/// Below this ratio of the shorter side to the longer the arc tangent is
/// the ratio, or a quarter or half turn plus or minus it, to well below a
/// unit in the last place: the ratio is taken as one division.
const TINY_RATIO: f64 = 1.0e-270;

/// `Math.atan2` of the pinned browser, correctly rounded: the ratio of the
/// shorter side to the longer, both scaled by the same power of two, goes
/// through the odd power series in double-double arithmetic after a
/// reduction to the nearest axis or diagonal; a NaN gives
/// `0x7ff8000000000000`.
///
/// # Quirk
/// A nonzero `vertical` whose angle rounds to zero against a finite
/// `horizontal` gives `+0`, also below zero (`atan2(-1e-200, 1e200)`),
/// where `-0` or an infinite `horizontal` gives `-0`
/// (`browser_math_matches_bits`).
pub(crate) fn atan2(vertical: f64, horizontal: f64) -> f64 {
    if vertical.is_nan() || horizontal.is_nan() {
        return f64::from_bits(ANGLE_NAN);
    }
    let across = horizontal.abs();
    let down = vertical.abs();
    let large = across.max(down);
    let small = across.min(down);
    let mut angle = first_octant(small, large);
    if down > across {
        angle = CIRCLE_HALF.scale(HALF).add(angle.neg());
    }
    if horizontal.is_sign_negative() {
        angle = CIRCLE_HALF.add(angle.neg());
    }
    let result = angle.0.copysign(vertical);
    if result == 0.0 && vertical != 0.0 && horizontal.is_finite() {
        return 0.0;
    }
    result
}

/// The arc tangent of `small / large`, from zero to pi/4, for magnitudes
/// with `small <= large`; zero over zero is zero and infinity over
/// infinity pi/4.
fn first_octant(small: f64, large: f64) -> Pair {
    if small == 0.0 || (large.is_infinite() && small.is_finite()) {
        return Pair(0., 0.);
    }
    if small.to_bits() == large.to_bits() {
        return CIRCLE_HALF.scale(QUARTER);
    }
    if small / large < TINY_RATIO {
        return Pair(small / large, 0.);
    }
    let shift = libm::ilogb(large);
    let shorter = libm::scalbn(small, -shift);
    let longer = libm::scalbn(large, -shift);
    if shorter <= longer * HALF {
        return Pair(shorter, 0.).div(Pair(longer, 0.)).series();
    }
    let reduced = Pair::sum(shorter, -longer).div(Pair::sum(shorter, longer));
    CIRCLE_HALF.scale(QUARTER).add(reduced.series())
}

/// Below this magnitude the browser's sine of an angle is the angle less
/// [`TINY_SINE_STEP`] of it.
const TINY_ANGLE: f64 = 1.0 / 67_108_864.0;

/// The part of a tiny angle its sine takes off, 2^-54.
///
/// # Quirk
/// The product is rounded before the subtraction: where it rounds to half
/// a unit in the last place of the angle, between 2^-1022 and 2^-1019, the
/// sine is the even neighbor (`0x003a8b69f1d4f449` gives
/// `0x003a8b69f1d4f448`), not the angle (`browser_math_matches_bits`).
const TINY_SINE_STEP: f64 = 1.0 / 18_014_398_509_481_984.0;

/// Terms of the sine and cosine series at a rest of at most pi/4: the
/// first left out is below 2^-118.
const WAVE_TERMS: u32 = 15;

/// Sine or cosine of a finite angle, correctly rounded as the pinned
/// browser gives them: the angle is reduced exactly by quarter turns
/// ([`crate::reduce::reduce`]) above pi/4, and the rest goes through the
/// power series in double-double arithmetic. NaN and the infinities give
/// `0x7ff8000000000000`, zeros and subnormal values libm's results.
pub(crate) fn wave(angle: f64, cosine: bool) -> f64 {
    use core::f64::consts::FRAC_PI_4;
    if !angle.is_finite() {
        return f64::from_bits(ANGLE_NAN);
    }
    if !angle.is_normal() {
        if cosine {
            return libm::cos(angle);
        }
        return libm::sin(angle);
    }
    let magnitude = angle.abs();
    if magnitude < TINY_ANGLE && !cosine {
        return angle - angle * TINY_SINE_STEP;
    }
    let parts = if magnitude <= FRAC_PI_4 {
        crate::reduce::Reduced {
            quadrant: 0,
            rest: Pair(magnitude, 0.),
        }
    } else {
        crate::reduce::reduce(magnitude)
    };
    let quadrant = parts.quadrant;
    let reduced = parts.rest;
    let even = cosine ^ (quadrant % 2 == 1);
    let mut negative = matches!((cosine, quadrant), (false, 2 | 3) | (true, 1 | 2));
    if !cosine && angle.is_sign_negative() {
        negative = !negative;
    }
    let ratio = reduced.mul(reduced).neg();
    let mut term = if even {
        Pair(1., 0.)
    } else {
        reduced
    };
    let mut result = term;
    for index in 1..WAVE_TERMS {
        let order = index * 2 + u32::from(!even);
        term = term
            .mul(ratio)
            .div(Pair(f64::from(order * (order - 1)), 0.));
        result = result.add(term);
    }
    if negative {
        -result.0
    } else {
        result.0
    }
}
