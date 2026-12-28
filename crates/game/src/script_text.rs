//! JavaScript operations on strings that the map loader applies to the
//! text of a map: `parseFloat`, `parseInt` without a radix, `length` and
//! `charAt` in UTF-16 code units, and the conversion of a number to its
//! string for concatenation. Each follows ECMA-262 and V8 as the browser
//! runs them, not Rust's own parsing.
use alloc::string::String;
use alloc::vec::Vec;
use core::str::FromStr;

/// Number of significant bits of a double.
const SIGNIFICAND_BITS: usize = 53;

/// Radix of `parseInt` after a `0x` prefix.
const HEXADECIMAL: u32 = 16;

/// Radix of `parseInt` without a prefix.
const DECIMAL: u32 = 10;

/// White space and line terminators that `parseFloat` and `parseInt` trim
/// from the start: `StrWhiteSpaceChar` of ECMA-262.
pub(crate) fn is_string_space(character: char) -> bool {
    matches!(
        character,
        '\u{9}'..='\u{d}'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    )
}

/// Count of leading ASCII digits.
fn digit_count(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count()
}

/// Length of the longest prefix of `bytes` that is a
/// `StrUnsignedDecimalLiteral` without `Infinity`; zero when none is.
fn unsigned_decimal_prefix(bytes: &[u8]) -> usize {
    let whole = digit_count(bytes);
    let mut length = whole;
    let mut fraction = 0;
    if let Some(b'.') = bytes.get(whole) {
        fraction = digit_count(bytes.get(whole + 1..).unwrap_or_default());
        if whole > 0 || fraction > 0 {
            length = whole + 1 + fraction;
        }
    }
    if whole == 0 && fraction == 0 {
        return 0;
    }
    if let Some(b'e' | b'E') = bytes.get(length) {
        let after = bytes.get(length + 1..).unwrap_or_default();
        let sign = usize::from(matches!(after.first(), Some(b'+' | b'-')));
        let exponent = digit_count(after.get(sign..).unwrap_or_default());
        if exponent > 0 {
            length += 1 + sign + exponent;
        }
    }
    length
}

/// `parseFloat(text)`: the longest prefix of the trimmed text that is a
/// decimal literal, with an optional sign, or `Infinity`, rounded to
/// nearest; NaN when there is none.
#[must_use]
pub fn parse_float(text: &str) -> f64 {
    let trimmed = text.trim_start_matches(is_string_space);
    let bytes = trimmed.as_bytes();
    let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let unsigned = bytes.get(sign..).unwrap_or_default();
    if unsigned.starts_with(b"Infinity") {
        let is_negative = bytes.first() == Some(&b'-');
        let infinity = if is_negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
        return infinity;
    }
    let length = unsigned_decimal_prefix(unsigned);
    if length == 0 {
        return f64::NAN;
    }
    trimmed
        .get(..sign + length)
        .and_then(|literal| f64::from_str(literal).ok())
        .unwrap_or(f64::NAN)
}

/// Round a big-endian bit string without leading zeros to the nearest
/// double, ties to even.
fn rounded_binary(bits: &[bool]) -> f64 {
    let (kept, dropped) = bits.split_at(bits.len().min(SIGNIFICAND_BITS));
    let mut value = 0.0;
    for bit in kept {
        value = value * 2.0 + f64::from(u8::from(*bit));
    }
    if let Some((half, rest)) = dropped.split_first() {
        let is_odd = kept.last() == Some(&true);
        let rounds_up = *half && (rest.contains(&true) || is_odd);
        if rounds_up {
            value += 1.0;
        }
    }
    for _ in dropped {
        value *= 2.0;
    }
    value
}

/// Value of hexadecimal digits, rounded to nearest as V8 rounds a radix
/// that is a power of two.
fn hexadecimal_value(digits: &[u8]) -> f64 {
    let mut bits: Vec<bool> = Vec::new();
    for byte in digits {
        let value = char::from(*byte).to_digit(HEXADECIMAL).unwrap_or_default();
        for position in (0..HEXADECIMAL.trailing_zeros()).rev() {
            let bit = (value >> position) & 1 == 1;
            if bit || !bits.is_empty() {
                bits.push(bit);
            }
        }
    }
    rounded_binary(&bits)
}

/// `parseInt(text)` without a radix: the leading digits of the trimmed
/// text after an optional sign, hexadecimal after `0x` or `0X`; NaN
/// without digits. A negative zero result keeps its sign.
#[must_use]
pub fn parse_int(text: &str) -> f64 {
    let trimmed = text.trim_start_matches(is_string_space);
    let bytes = trimmed.as_bytes();
    let is_negative = bytes.first() == Some(&b'-');
    let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let mut rest = bytes.get(sign..).unwrap_or_default();
    let mut radix = DECIMAL;
    if let [b'0', b'x' | b'X', after @ ..] = rest {
        rest = after;
        radix = HEXADECIMAL;
    }
    let length = rest
        .iter()
        .take_while(|byte| char::from(**byte).is_digit(radix))
        .count();
    let digits = rest.get(..length).unwrap_or_default();
    if digits.is_empty() {
        return f64::NAN;
    }
    let magnitude = if radix == HEXADECIMAL {
        hexadecimal_value(digits)
    } else {
        core::str::from_utf8(digits)
            .ok()
            .and_then(|literal| f64::from_str(literal).ok())
            .unwrap_or(f64::NAN)
    };
    if is_negative {
        return -magnitude;
    }
    magnitude
}

/// `parseInt(text, 10)`: as [`parse_int`], with no hexadecimal prefix,
/// so `0x10` reads as 0.
#[must_use]
pub fn parse_int_decimal(text: &str) -> f64 {
    let trimmed = text.trim_start_matches(is_string_space);
    let bytes = trimmed.as_bytes();
    let is_negative = bytes.first() == Some(&b'-');
    let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let rest = bytes.get(sign..).unwrap_or_default();
    let length = rest
        .iter()
        .take_while(|byte| char::from(**byte).is_digit(DECIMAL))
        .count();
    let digits = rest.get(..length).unwrap_or_default();
    if digits.is_empty() {
        return f64::NAN;
    }
    let magnitude = core::str::from_utf8(digits)
        .ok()
        .and_then(|literal| f64::from_str(literal).ok())
        .unwrap_or(f64::NAN);
    if is_negative {
        return -magnitude;
    }
    magnitude
}

/// The radix of [`parse_int_base36`].
const BASE36: u32 = 36;

/// The largest multiplier of a part of [`parse_int_base36`]: a part's
/// multiplier times the radix stays within 32 bits.
const PART_MULTIPLIER_LIMIT: u32 = u32::MAX / BASE36;

/// `parseInt(text, 36)`: the digits `0`–`9`, `a`–`z` and `A`–`Z` after the
/// leading white space and an optional sign; NaN without digits. As V8
/// reads a radix that is not a power of two, the digits are read in
/// parts whose multiplier stays within 32 bits, each part added to the
/// value so far times its multiplier in double precision.
#[must_use]
pub fn parse_int_base36(text: &str) -> f64 {
    let trimmed = text.trim_start_matches(is_string_space);
    let bytes = trimmed.as_bytes();
    let is_negative = bytes.first() == Some(&b'-');
    let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let rest = bytes.get(sign..).unwrap_or_default();
    let digits: Vec<u32> = rest
        .iter()
        .map_while(|byte| char::from(*byte).to_digit(BASE36))
        .collect();
    if digits.is_empty() {
        return f64::NAN;
    }
    let mut value = 0.0;
    let mut position = 0;
    while position < digits.len() {
        let mut part: u32 = 0;
        let mut multiplier: u32 = 1;
        while let Some(digit) = digits.get(position) {
            let next = multiplier.saturating_mul(BASE36);
            if next > PART_MULTIPLIER_LIMIT {
                break;
            }
            part = part.wrapping_mul(BASE36).wrapping_add(*digit);
            multiplier = next;
            position += 1;
        }
        value = value * f64::from(multiplier) + f64::from(part);
    }
    if is_negative {
        return -value;
    }
    value
}

/// `parseInt(text, 16)`: as [`parse_int`], with every digit read as
/// hexadecimal, after an optional `0x` or `0X`.
#[must_use]
pub fn parse_int_hexadecimal(text: &str) -> f64 {
    let trimmed = text.trim_start_matches(is_string_space);
    let bytes = trimmed.as_bytes();
    let is_negative = bytes.first() == Some(&b'-');
    let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let mut rest = bytes.get(sign..).unwrap_or_default();
    if let [b'0', b'x' | b'X', after @ ..] = rest {
        rest = after;
    }
    let length = rest
        .iter()
        .take_while(|byte| char::from(**byte).is_digit(HEXADECIMAL))
        .count();
    let digits = rest.get(..length).unwrap_or_default();
    if digits.is_empty() {
        return f64::NAN;
    }
    let magnitude = hexadecimal_value(digits);
    if is_negative {
        return -magnitude;
    }
    magnitude
}

/// `text.trim()`: the text without the white space and line terminators
/// of ECMA-262 at either end.
#[must_use]
pub fn trim(text: &str) -> &str {
    text.trim_matches(is_string_space)
}

/// `text.length`: the count of UTF-16 code units.
#[must_use]
pub fn utf16_length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text.charAt(0)` compared with an ASCII character: the first UTF-16
/// code unit equals it.
#[must_use]
pub fn starts_with_unit(text: &str, character: char) -> bool {
    text.encode_utf16().next() == Some(u16::try_from(u32::from(character)).unwrap_or(u16::MAX))
}

/// `text.substr(1)`: the text after its first UTF-16 code unit. A first
/// character outside the basic plane leaves its low surrogate, which no
/// Rust string holds; it is replaced by U+FFFD.
#[must_use]
pub fn after_first_unit(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().skip(1).collect();
    String::from_utf16_lossy(&units)
}
