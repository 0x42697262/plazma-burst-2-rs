//! `Math.pow` as the pinned browser computes it on Linux `x86_64`.
//!
//! The algorithm is `pow` of Arm optimized-routines (`math/scalar/ha/pow.c`,
//! MIT OR Apache-2.0 WITH LLVM-exception), the code glibc's `pow` runs on a
//! CPU with fused multiply-add: every `a * b + c` the C source writes is one
//! fused operation, as GCC contracts it, except the two of the underflow
//! case of [`special_case`]. Chrome for Testing 156.0.8078.4 and
//! Node 26 agree with this port bit for bit on 339,000 recorded calls,
//! except that `Math.pow(x, 2)` is `x * x` and `Math.pow(x, 0.5)` a square
//! root, which `js_pow` handles before calling [`pow`].
use crate::pow::constants::{
    EXP_POLY, EXP_TABLE, EXP_TABLE_BITS, EXPONENT_AND_SIGN, EXPONENT_FIELD, EXPONENT_ONE,
    INV_LN2_N, INVALID_RESULT, LN2_HIGH, LN2_LOW, LOG_OFFSET, LOG_POLY, LOG_TABLE, LOG_TABLE_BITS,
    MANTISSA_BITS, NEG_LN2_HIGH_N, NEG_LN2_LOW_N, NEGATIVE_K, OVERFLOW_SCALE, OVERFLOW_STEP,
    OVERFLOW_VALUE, ROUNDING_SHIFT, SIGN_BIAS, SIGN_BIT, SIGN_SHIFT, SMALLEST_NORMAL,
    SUBNORMAL_SCALE, TABLE_SIZE, TOP_EXPONENT_HUGE, TOP_EXPONENT_TINY, TOP_HUGE, TOP_LARGE,
    TOP_NEGATIVE, TOP_TINY, TOP_WRAP, UNDERFLOW_STEP, UNDERFLOW_VALUE,
};
use libm::fma;

mod constants;

/// The binary64 value one.
const ONE: f64 = 1.0;

/// The sign, exponent and top of the fraction: `top12`.
fn top12(value: f64) -> u32 {
    u32::try_from(value.to_bits() >> MANTISSA_BITS).unwrap_or(u32::MAX)
}

/// Zero, infinity or NaN: `zeroinfnan`.
fn is_zero_infinity_or_nan(bits: u64) -> bool {
    bits.wrapping_mul(2).wrapping_sub(1) >= f64::INFINITY.to_bits().wrapping_mul(2).wrapping_sub(1)
}

/// Whether the exponent is an integer: not one (`0`), odd (`1`) or even
/// (`2`): `checkint`.
fn integer_kind(bits: u64) -> u8 {
    let exponent = bits >> MANTISSA_BITS & EXPONENT_FIELD;
    if exponent < EXPONENT_ONE {
        return 0;
    }
    if exponent > EXPONENT_ONE + MANTISSA_BITS {
        return 2;
    }
    let unit = 1_u64 << (EXPONENT_ONE + MANTISSA_BITS - exponent);
    if bits & (unit - 1) != 0 {
        return 0;
    }
    if bits & unit != 0 {
        return 1;
    }
    2
}

/// `(sign ? -value : value) * value`: `xflow`.
fn flow(is_negative: bool, value: f64) -> f64 {
    let signed = if is_negative {
        -value
    } else {
        value
    };
    signed * value
}

/// Natural log of the base bits as a rounded head and a tail with about 15
/// more bits: `log_inline`.
fn log_inline(base_bits: u64) -> (f64, f64) {
    let reduced = base_bits.wrapping_sub(LOG_OFFSET);
    let row = (reduced >> (MANTISSA_BITS - LOG_TABLE_BITS)) % TABLE_SIZE;
    let exponent = i64::from_ne_bytes(reduced.to_ne_bytes()) >> MANTISSA_BITS;
    let mantissa_bits = base_bits.wrapping_sub(reduced & EXPONENT_AND_SIGN);
    let mantissa = f64::from_bits(mantissa_bits);
    let exponent_value = f64::from(i32::try_from(exponent).unwrap_or(i32::MAX));
    let Some(&[inverse, log_center, log_center_tail]) = usize::try_from(row)
        .ok()
        .and_then(|index| LOG_TABLE.get(index))
    else {
        return (f64::NAN, f64::NAN);
    };
    let [first, second, third, fourth, fifth, sixth, seventh] = LOG_POLY;
    let ratio = fma(mantissa, inverse, -ONE);
    let head = fma(exponent_value, LN2_HIGH, log_center);
    let sum = head + ratio;
    let low_first = fma(exponent_value, LN2_LOW, log_center_tail);
    let low_second = head - sum + ratio;
    let scaled = first * ratio;
    let square = ratio * scaled;
    let cube = ratio * square;
    let high = sum + square;
    let low_third = fma(scaled, ratio, -square);
    let low_fourth = sum - high + square;
    let inner = fma(
        square,
        fma(ratio, seventh, sixth),
        fma(ratio, fifth, fourth),
    );
    let series = fma(square, inner, fma(ratio, third, second));
    let low = fma(
        cube,
        series,
        low_first + low_second + low_third + low_fourth,
    );
    let result = high + low;
    (result, high - result + low)
}

/// A result that may overflow or underflow, computed without double
/// rounding: `specialcase`.
///
/// # Quirk
/// Where the power may underflow, the pinned browser rounds the products
/// `scale * polynomial` before adding, where it overflows it fuses them,
/// as the rest of the routine does: `Math.pow` of `0x3401b032d6cf3e75`
/// and `0x401290c55843225a` is `0x0891fb987d98d856`, one bit below the
/// fused result (`browser_math_matches_bits`; 90 more powers picked where
/// the variants differ agree only with this one).
fn special_case(polynomial: f64, scale_bits: u64, reduced: u64) -> f64 {
    if reduced & NEGATIVE_K == 0 {
        let scale = f64::from_bits(scale_bits.wrapping_sub(OVERFLOW_STEP));
        let result = fma(scale, polynomial, scale);
        return result * OVERFLOW_SCALE;
    }
    let adjusted = scale_bits.wrapping_add(UNDERFLOW_STEP);
    let scale = f64::from_bits(adjusted);
    let mut result = scale + scale * polynomial;
    if result.abs() < ONE {
        let one = if result < 0.0 {
            -ONE
        } else {
            ONE
        };
        let mut low = (scale - result) + scale * polynomial;
        let high = one + result;
        low += one - high + result;
        result = (high + low) - one;
        if result == 0.0 {
            result = f64::from_bits(adjusted & SIGN_BIT);
        }
    }
    SMALLEST_NORMAL * result
}

/// `sign * exp(value + tail)`, the sign set by `sign_bias`: `exp_inline`.
fn exp_inline(value: f64, tail: f64, sign_bias: u64) -> f64 {
    let is_negative = sign_bias != 0;
    let mut top = top12(value) & u32::try_from(EXPONENT_FIELD).unwrap_or(u32::MAX);
    if top.wrapping_sub(TOP_TINY) >= TOP_LARGE.wrapping_sub(TOP_TINY) {
        if top.wrapping_sub(TOP_TINY) >= TOP_WRAP {
            let one = ONE + value;
            if is_negative {
                return -one;
            }
            return one;
        }
        if top >= TOP_HUGE {
            if value.to_bits() >> SIGN_SHIFT != 0 {
                return flow(is_negative, UNDERFLOW_VALUE);
            }
            return flow(is_negative, OVERFLOW_VALUE);
        }
        top = 0;
    }
    let shifted = fma(INV_LN2_N, value, ROUNDING_SHIFT);
    let reduced = shifted.to_bits();
    let multiple = shifted - ROUNDING_SHIFT;
    let remainder = fma(
        multiple,
        NEG_LN2_LOW_N,
        fma(multiple, NEG_LN2_HIGH_N, value),
    ) + tail;
    let index = 2 * (reduced % (1 << EXP_TABLE_BITS));
    let exponent = reduced.wrapping_add(sign_bias) << (MANTISSA_BITS - EXP_TABLE_BITS);
    let entry = |offset: u64| {
        usize::try_from(index + offset)
            .ok()
            .and_then(|position| EXP_TABLE.get(position))
            .copied()
    };
    let (Some(table_tail), Some(table_head)) = (entry(0), entry(1)) else {
        return f64::NAN;
    };
    let scale_bits = table_head.wrapping_add(exponent);
    let [second, third, fourth, fifth] = EXP_POLY;
    let square = remainder * remainder;
    let polynomial = fma(
        square * square,
        fma(remainder, fifth, fourth),
        fma(
            square,
            fma(remainder, third, second),
            f64::from_bits(table_tail) + remainder,
        ),
    );
    if top == 0 {
        return special_case(polynomial, scale_bits, reduced);
    }
    let scale = f64::from_bits(scale_bits);
    fma(scale, polynomial, scale)
}

/// `pow(base, exponent)` with C's special cases.
///
/// Original: `pow`, Arm optimized-routines `math/scalar/ha/pow.c`, as glibc
/// runs it with fused multiply-add.
pub(crate) fn pow(base: f64, exponent: f64) -> f64 {
    let mut sign_bias = 0_u64;
    let mut base_bits = base.to_bits();
    let exponent_bits = exponent.to_bits();
    let mut top_base = top12(base);
    let top_exponent = top12(exponent);
    let field = u32::try_from(EXPONENT_FIELD).unwrap_or(u32::MAX);
    let exponent_is_extreme = (top_exponent & field).wrapping_sub(TOP_EXPONENT_TINY)
        >= TOP_EXPONENT_HUGE - TOP_EXPONENT_TINY;
    if top_base.wrapping_sub(1) >= field - 1 || exponent_is_extreme {
        let one_bits = ONE.to_bits();
        let infinity_bits = f64::INFINITY.to_bits();
        if is_zero_infinity_or_nan(exponent_bits) {
            if exponent_bits.wrapping_mul(2) == 0 || base_bits == one_bits {
                return ONE;
            }
            if base_bits.wrapping_mul(2) > infinity_bits.wrapping_mul(2)
                || exponent_bits.wrapping_mul(2) > infinity_bits.wrapping_mul(2)
            {
                return base + exponent;
            }
            if base_bits.wrapping_mul(2) == one_bits.wrapping_mul(2) {
                return ONE;
            }
            let is_below_one = base_bits.wrapping_mul(2) < one_bits.wrapping_mul(2);
            if is_below_one == (exponent_bits >> SIGN_SHIFT == 0) {
                return 0.0;
            }
            return exponent * exponent;
        }
        if is_zero_infinity_or_nan(base_bits) {
            let mut square = base * base;
            if base_bits >> SIGN_SHIFT != 0 && integer_kind(exponent_bits) == 1 {
                square = -square;
            }
            if exponent_bits >> SIGN_SHIFT != 0 {
                return ONE / square;
            }
            return square;
        }
        if base_bits >> SIGN_SHIFT != 0 {
            let kind = integer_kind(exponent_bits);
            if kind == 0 {
                return INVALID_RESULT;
            }
            if kind == 1 {
                sign_bias = SIGN_BIAS;
            }
            base_bits &= !SIGN_BIT;
            top_base &= field;
        }
        if exponent_is_extreme {
            if base_bits == one_bits {
                return ONE;
            }
            if top_exponent & field < TOP_EXPONENT_TINY {
                if base_bits > one_bits {
                    return ONE + exponent;
                }
                return ONE - exponent;
            }
            let is_overflow = (base_bits > one_bits) == (top_exponent < TOP_NEGATIVE);
            if is_overflow {
                return flow(false, OVERFLOW_VALUE);
            }
            return flow(false, UNDERFLOW_VALUE);
        }
        if top_base == 0 {
            base_bits = (base * SUBNORMAL_SCALE).to_bits() & !SIGN_BIT;
            base_bits = base_bits.wrapping_sub(MANTISSA_BITS << MANTISSA_BITS);
        }
    }
    let (high, low) = log_inline(base_bits);
    let product = exponent * high;
    let product_tail = fma(exponent, low, fma(exponent, high, -product));
    exp_inline(product, product_tail, sign_bias)
}
