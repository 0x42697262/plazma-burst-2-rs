//! Compensated angle reduction for `aim`. A rounded quotient
//! followed by atan and subtraction from pi loses a bit on the
//! second sample in the pointer replay.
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

/// Reduce to the nearest axis or diagonal before summing the odd power series.
/// Delegate signed zeros, nonfinite inputs and extreme exponents to libm.
pub(crate) fn atan2(vertical: f64, horizontal: f64) -> f64 {
    let across = horizontal.abs();
    let down = vertical.abs();
    let small = across.min(down);
    let large = across.max(down);
    if !vertical.is_normal()
        || !horizontal.is_normal()
        || large > f64::MAX * HALF
        || small / large < f64::EPSILON
    {
        return libm::atan2(vertical, horizontal);
    }
    let mut angle = if small <= large * HALF {
        Pair(small, 0.).div(Pair(large, 0.)).series()
    } else {
        let reduced = Pair::sum(small, -large).div(Pair::sum(small, large));
        CIRCLE_HALF.scale(QUARTER).add(reduced.series())
    };
    if down > across {
        angle = CIRCLE_HALF.scale(HALF).add(angle.neg());
    }
    if horizontal < 0. {
        angle = CIRCLE_HALF.add(angle.neg());
    }
    angle.0.copysign(vertical)
}

/// Reduced sine and cosine for ordinary player angles. The idle swing grows by a quarter
/// turn per tick. Subtract complete turns with the residual of pi before reducing quadrants.
/// Reserve at least 76 bits of absolute precision in this step. The first omitted term at
/// pi/4 is smaller than 2^-100.
pub(crate) fn wave(angle: f64, cosine: bool) -> f64 {
    use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, TAU};
    const WAVE_TERMS: u32 = 15;
    const DIRECT_LIMIT: f64 = 1_073_741_824.;
    const DOUBLE: f64 = 2.;
    if !angle.is_normal() || angle.abs() > DIRECT_LIMIT {
        if cosine {
            return libm::cos(angle);
        }
        return libm::sin(angle);
    }
    let mut reduced = Pair(angle.abs(), 0.);
    if reduced.0 > TAU {
        let turns = libm::floor(reduced.0 / TAU);
        reduced = reduced.add(CIRCLE_HALF.mul(Pair(-DOUBLE * turns, 0.)));
    }
    let mut even = cosine;
    let mut negative = !cosine && angle.is_sign_negative();
    while reduced.0 > FRAC_PI_4 {
        reduced = reduced.add(Pair(-FRAC_PI_2, -CIRCLE_HALF.1 * HALF));
        negative ^= even;
        even = !even;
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
