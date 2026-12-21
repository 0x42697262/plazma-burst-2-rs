use crate::constants::{
    EXPONENT_BIAS, FRACTION_BITS, FRACTION_MASK, HALF, IMPLICIT_BIT, NEGATIVE_ROOT, UNIT_EXPONENT,
    WRAP_EXPONENT,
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
