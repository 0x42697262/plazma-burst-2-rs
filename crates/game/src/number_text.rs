//! The string of a number as JavaScript writes it with `String(number)`
//! and in concatenation: ECMA-262 `Number::toString` in radix 10. Rust's
//! `{:e}` gives the shortest digits that read back to the same double,
//! the same digits V8 picks; this module lays them out as JavaScript does.
use alloc::format;
use alloc::string::String;
use core::str::FromStr;

/// Text of `NaN`.
///
/// Original: `Number::toString` step 1, ECMA-262
const NOT_A_NUMBER: &str = "NaN";

/// Text of positive infinity; negative infinity gets [`MINUS`] before it.
///
/// Original: `Number::toString` step 4, ECMA-262
const INFINITY: &str = "Infinity";

/// Text of both zeros, and the digit that pads the layouts.
///
/// Original: `Number::toString` step 2, ECMA-262
const ZERO: &str = "0";

/// Sign of a negative number and of a negative exponent.
///
/// Original: `Number::toString` steps 3 and 11, ECMA-262
const MINUS: &str = "-";

/// Sign of a positive exponent.
///
/// Original: `Number::toString` step 11, ECMA-262
const PLUS: &str = "+";

/// Marker of the exponent in both Rust's `{:e}` and JavaScript.
///
/// Original: `Number::toString` step 11, ECMA-262
const EXPONENT_MARKER: &str = "e";

/// Decimal point.
///
/// Original: `Number::toString` steps 8 and 11, ECMA-262
const POINT: &str = ".";

/// Start of a number below one written without an exponent.
///
/// Original: `Number::toString` step 9, ECMA-262
const ZERO_POINT: &str = "0.";

/// Largest decimal exponent `n` written without an exponent.
///
/// Original: `Number::toString` steps 7 and 8, ECMA-262
const LARGEST_PLAIN_EXPONENT: i32 = 21;

/// Smallest decimal exponent `n` written without an exponent is one above
/// this.
///
/// Original: `Number::toString` step 9, ECMA-262
const SMALLEST_PLAIN_EXPONENT: i32 = -6;

/// The shortest decimal digits of a finite positive `magnitude` and its
/// exponent `n`, the position of the decimal point after the first digit
/// counted from the left: `magnitude = 0.digits × 10^n`.
fn shortest_digits(magnitude: f64) -> Option<(String, i32)> {
    let scientific = format!("{magnitude:e}");
    let (mantissa, exponent) = scientific.split_once(EXPONENT_MARKER)?;
    let exponent = i32::from_str(exponent).ok()?;
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    Some((digits, exponent.checked_add(1)?))
}

/// `count` padding zeros; none when `count` is not positive.
fn zeros(count: i32) -> String {
    ZERO.repeat(usize::try_from(count).unwrap_or_default())
}

/// Lays out the digits of a finite positive number per steps 7 to 11.
fn layout(digits: &str, exponent: i32) -> String {
    let digit_count = i32::try_from(digits.len()).unwrap_or(i32::MAX);
    if digit_count <= exponent && exponent <= LARGEST_PLAIN_EXPONENT {
        return format!("{digits}{}", zeros(exponent - digit_count));
    }
    if 0 < exponent && exponent <= LARGEST_PLAIN_EXPONENT {
        let split = usize::try_from(exponent).unwrap_or_default();
        if let Some((whole, fraction)) = digits.split_at_checked(split) {
            return format!("{whole}{POINT}{fraction}");
        }
    }
    if SMALLEST_PLAIN_EXPONENT < exponent && exponent <= 0 {
        return format!("{ZERO_POINT}{}{digits}", zeros(-exponent));
    }
    let power = exponent - 1;
    let sign = if power < 0 {
        MINUS
    } else {
        PLUS
    };
    let power = power.unsigned_abs();
    match digits.split_at_checked(1) {
        Some((first, rest)) if !rest.is_empty() => {
            format!("{first}{POINT}{rest}{EXPONENT_MARKER}{sign}{power}")
        }
        _ => format!("{digits}{EXPONENT_MARKER}{sign}{power}"),
    }
}

/// The string of `value` as JavaScript's `String(value)` gives it: `NaN`,
/// `Infinity`, `-Infinity`, `0` for both zeros, and otherwise the shortest
/// digits that read back to `value`, plain from `1e-6` up to below `1e21`
/// and with an exponent such as `1e+21` or `1.5e-7` outside.
///
/// Original: `Number::toString`, ECMA-262 (radix 10)
#[must_use]
pub fn number_to_string(value: f64) -> String {
    if value.is_nan() {
        return String::from(NOT_A_NUMBER);
    }
    if value == 0.0 {
        return String::from(ZERO);
    }
    if value < 0.0 {
        return format!("{MINUS}{}", number_to_string(-value));
    }
    if value.is_infinite() {
        return String::from(INFINITY);
    }
    match shortest_digits(value) {
        Some((digits, exponent)) => layout(&digits, exponent),
        None => format!("{value}"),
    }
}
