use crate::constants::{
    DECIMAL_LOWER, DECIMAL_UPPER, DIGIT_RADIX, EXPONENT_BIAS, FRACTION_BITS, FRACTION_MASK, HALF,
    IMPLICIT_BIT, NEGATIVE_ROOT, SQUARE, UNIT, UNIT_EXPONENT, WRAP_EXPONENT,
};

/// Round to the nearest integer, resolving ties toward positive infinity.
/// Port of Math.round at game/scripts/frame2.js:20291–20292.
///
/// # Quirk
/// Negative inputs round to negative zero when their
/// magnitude is at most one half. Adding half before truncation would also
/// round the binary64 neighbor just below half incorrectly.
#[must_use]
pub fn js_round(value: f64) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    let fraction = value % 1.0;
    let integer = value - fraction;
    if fraction >= HALF {
        return integer + 1.0;
    }
    if fraction < -HALF {
        return integer - 1.0;
    }
    integer.copysign(value)
}

/// Truncate toward zero and retain the low 32 bits as a signed integer.
/// Port of double bitwise complement at game/scripts/frame2.js:11446,11453.
///
/// Subunit values truncate to zero. Exponents high enough to shift all
/// significant bits past the low word include infinities and NaNs.
#[must_use]
pub fn to_int32(value: f64) -> i32 {
    let bits = value.abs().to_bits();
    let exponent = bits >> FRACTION_BITS;
    if !(EXPONENT_BIAS..WRAP_EXPONENT).contains(&exponent) {
        return 0;
    }
    let significand = (bits & FRACTION_MASK) | IMPLICIT_BIT;
    let magnitude = if exponent < UNIT_EXPONENT {
        significand >> (UNIT_EXPONENT - exponent)
    } else {
        significand << (exponent - UNIT_EXPONENT)
    };
    let [first, second, third, fourth, ..] = magnitude.to_le_bytes();
    let low = i32::from_le_bytes([first, second, third, fourth]);
    if value.is_sign_negative() {
        low.wrapping_neg()
    } else {
        low
    }
}

/// Round down for grid coordinates, including negative ones.
/// Port of Math.floor at game/scripts/frame2.js:6914–6915.
#[must_use]
pub fn js_floor(value: f64) -> f64 {
    libm::floor(value)
}

/// Round up for pressure counters.
/// Port of Math.ceil at game/scripts/frame2.js:25721,25728.
///
/// # Quirk
/// Values in (-1, 0) round to negative zero, as in JavaScript.
#[must_use]
pub fn js_ceil(value: f64) -> f64 {
    libm::ceil(value)
}

/// Compute the root used when choosing a spatial grid size.
/// Port of Math.sqrt at game/scripts/frame2.js:11453.
///
/// # Quirk
/// The recorded browser returns a negative quiet NaN for negative inputs.
/// Preserve the sign of an existing quiet NaN separately. See
/// `square_roots_match_browser_bits` for the exact tested inputs.
#[must_use]
pub fn js_sqrt(value: f64) -> f64 {
    if value.is_nan() {
        return value;
    }
    if value < 0.0 {
        return NEGATIVE_ROOT;
    }
    libm::sqrt(value)
}

/// Angle in radians used by character clip placement.
/// Port of Math.atan2 at game/scripts/frame2.js:7923,7929,7977,8007,8021,8033,36383.
#[must_use]
pub fn js_atan2(vertical: f64, horizontal: f64) -> f64 {
    crate::angle::atan2(vertical, horizontal)
}

/// Port of Math.sin at game/scripts/frame2.js:36746–36751.
#[must_use]
pub fn js_sin(angle: f64) -> f64 {
    crate::angle::wave(angle, false)
}

/// Port of Math.cos at game/scripts/frame2.js:36751–36752.
#[must_use]
pub fn js_cos(angle: f64) -> f64 {
    crate::angle::wave(angle, true)
}

/// Raise a base to a power with the ECMAScript special cases.
/// Port of Math.pow at game/scripts/frame2.js:24811,24862 and in
/// `morph_with_time_scale` at 23593–23597.
///
/// # Quirk
/// Unlike C `pow`, a NaN exponent always gives NaN, and a base of magnitude
/// one with an infinite exponent gives NaN. An exponent of two is the
/// product `base * base`, and of one half the square root, with `+0` for
/// `-0` and `+Infinity` for `-Infinity`; every other power is glibc's
/// [`crate::pow::pow`], which is not always the nearest binary64 (Math.pow
/// of 0.5 and 0.48046875 is `0x3fe6ef9298593ae5` there and in the browser,
/// one bit above fdlibm's). `powers_match_node_bits` and
/// `powers_match_browser_bits` pin recorded results.
#[must_use]
pub fn js_pow(base: f64, exponent: f64) -> f64 {
    if exponent.is_nan() {
        return f64::NAN;
    }
    if exponent.is_infinite() && base.abs() == UNIT {
        return f64::NAN;
    }
    if exponent == SQUARE {
        return base * base;
    }
    if exponent == HALF {
        if base == f64::NEG_INFINITY {
            return f64::INFINITY;
        }
        return js_sqrt(base + 0.0);
    }
    crate::pow::pow(base, exponent)
}

/// Captures the first character that `core::fmt` writes.
struct LeadingDigit(Option<u32>);

impl core::fmt::Write for LeadingDigit {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        if self.0.is_none() {
            self.0 = text
                .chars()
                .next()
                .and_then(|first| first.to_digit(DIGIT_RADIX));
        }
        Ok(())
    }
}

/// Apply `parseFloat` to a number, which first converts it to its
/// shortest decimal string and parses that back: every number returns
/// itself except negative zero, which prints as `0`.
#[must_use]
pub fn parse_float_of_number(value: f64) -> f64 {
    if value == 0.0 {
        return 0.0;
    }
    value
}

/// Apply `parseInt` to a number, which first converts it to its shortest
/// decimal string. Port of parseInt at game/scripts/frame2.js:24477.
///
/// # Quirk
/// Magnitudes below 1e-6 or from 1e21 print with an exponent, so only the
/// leading significant digit is parsed: `parseInt(4e-7)` is 4. A negative
/// value above -1 gives negative zero; negative zero itself prints as `0`.
/// `integers_parse_like_node` pins recorded results.
#[must_use]
pub fn parse_int_of_number(value: f64) -> f64 {
    if !value.is_finite() {
        return f64::NAN;
    }
    if value == 0.0 {
        return 0.0;
    }
    let magnitude = value.abs();
    if (DECIMAL_LOWER..DECIMAL_UPPER).contains(&magnitude) {
        return libm::trunc(value);
    }
    let mut leading = LeadingDigit(None);
    if core::fmt::write(&mut leading, format_args!("{magnitude:e}")).is_err() {
        return f64::NAN;
    }
    let Some(digit) = leading.0 else {
        return f64::NAN;
    };
    f64::from(digit).copysign(value)
}
