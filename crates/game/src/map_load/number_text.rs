//! `String(number)` for any number: the text `value + ""` gives, which
//! the loader compares with map text (frame2.js:10465–10467).
use alloc::format;
use alloc::string::String;

/// Positions of the decimal point at or below which a number is written
/// without an exponent, and above which it is written with one
/// (ECMA-262 `Number::toString`, steps 6 to 10).
const PLAIN_LIMIT: i32 = 21;

/// The smallest decimal point position written as `0.000…` instead of
/// with an exponent.
const SMALL_LIMIT: i32 = -6;

/// `String(number)` as ECMA-262 `Number::toString(10)` writes it: the
/// shortest digits that read back as the number, without an exponent
/// from 1e-7 up to below 1e21, with one otherwise.
#[must_use]
pub fn number_text(number: f64) -> String {
    if number.is_nan() {
        return String::from("NaN");
    }
    if number == 0.0 {
        return String::from("0");
    }
    if number < 0.0 {
        return format!("-{}", number_text(-number));
    }
    if number.is_infinite() {
        return String::from("Infinity");
    }
    let scientific = format!("{number:e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let exponent: i32 = exponent.parse().unwrap_or_default();
    let point = exponent.saturating_add(1);
    let count = i32::try_from(digits.len()).unwrap_or(i32::MAX);
    if count <= point && point <= PLAIN_LIMIT {
        let zeros = usize::try_from(point.saturating_sub(count)).unwrap_or_default();
        return format!("{digits}{}", "0".repeat(zeros));
    }
    if 0 < point && point <= PLAIN_LIMIT {
        let split = usize::try_from(point).unwrap_or_default();
        let (whole, fraction) = digits.split_at(split.min(digits.len()));
        return format!("{whole}.{fraction}");
    }
    if SMALL_LIMIT < point && point <= 0 {
        let zeros = usize::try_from(point.saturating_neg()).unwrap_or_default();
        return format!("0.{}{digits}", "0".repeat(zeros));
    }
    let shown = point.saturating_sub(1);
    let sign = if shown < 0 {
        "-"
    } else {
        "+"
    };
    let (first, rest) = digits.split_at(1.min(digits.len()));
    let magnitude = shown.unsigned_abs();
    if rest.is_empty() {
        return format!("{first}e{sign}{magnitude}");
    }
    format!("{first}.{rest}e{sign}{magnitude}")
}
