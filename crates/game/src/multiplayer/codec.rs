//! The text forms of the network: numbers written in a base of the
//! characters that cannot be mistaken for the separators, the escapes of
//! the separators inside a field, and the flags packed into one number.
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::{js_floor, js_pow, js_round};

/// The separator of the messages of a packet.
pub const MESSAGE_SEPARATOR: char = '\u{1}';

/// The separator of the fields of a message.
pub const FIELD_SEPARATOR: char = '\u{2}';

/// The escape of [`MESSAGE_SEPARATOR`] inside a field.
const MESSAGE_ESCAPE: &str = "$.1";

/// The escape of [`FIELD_SEPARATOR`] inside a field.
const FIELD_ESCAPE: &str = "$.2";

/// The sign of a negative number, which the base leaves out.
const MINUS: char = '-';

/// The separator of the parts of a field, which the base leaves out.
pub const PART_SEPARATOR: char = '~';

/// The character codes the base is built from, the first included and
/// the last excluded.
const BASE_CODES: (u32, u32) = (1, 127);

/// The largest integer a double holds exactly, `Number.MAX_SAFE_INTEGER`.
pub const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// A missing element written into text.
const UNDEFINED_TEXT: &str = "undefined";

/// The flags one number holds at most.
const MAX_FLAGS: f64 = 31.0;

/// Which separators an escape covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escapes {
    /// Both separators, the connection class's full escape table.
    Both,
    /// The message separator only, the table of a packet's parts.
    Messages,
}

/// The digits of the base, in order: every character from code 1 to 126
/// but `-`, `~` and the two separators. The class builds it once, at the
/// page's start.
#[must_use]
pub fn base_digits() -> Vec<char> {
    let mut digits = Vec::new();
    let (first, end) = BASE_CODES;
    for code in first..end {
        let Some(character) = char::from_u32(code) else {
            continue;
        };
        if character == MINUS {
            continue;
        }
        if character == PART_SEPARATOR {
            continue;
        }
        if character == MESSAGE_SEPARATOR || character == FIELD_SEPARATOR {
            continue;
        }
        digits.push(character);
    }
    digits
}

/// A count as a JavaScript number.
fn count_number(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::MAX, f64::from)
}

/// A number written in the base: clamped to the safe integers, rounded,
/// its digits from the last, a `-` before a negative one. With
/// `zero_is_empty`, 0 is the empty text.
#[must_use]
#[expect(
    clippy::manual_clamp,
    reason = "The original clamps with two tests, which NaN passes"
)]
pub fn encode_number(number: f64, zero_is_empty: bool) -> String {
    let mut number = number;
    if number > MAX_SAFE_INTEGER {
        number = MAX_SAFE_INTEGER;
    } else if number < -MAX_SAFE_INTEGER {
        number = -MAX_SAFE_INTEGER;
    }
    if zero_is_empty && number == 0.0 {
        return String::new();
    }
    number = js_round(number);
    let mut text = String::new();
    let mut is_negative = false;
    if number < 0.0 {
        number *= -1.0;
        is_negative = true;
    }
    let digits = base_digits();
    let base = count_number(digits.len());
    loop {
        let remainder = number % base;
        let digit = digit_text(&digits, remainder);
        text.insert_str(0, &digit);
        number = js_floor(number / base);
        let continues = number > 0.0;
        if !continues {
            break;
        }
    }
    let mut written = String::new();
    if is_negative {
        written.push(MINUS);
    }
    written.push_str(&text);
    written
}

/// The digit of `remainder`, or `undefined` as text where it names none
/// (a NaN), as concatenating a missing element writes it.
#[expect(clippy::float_cmp, reason = "A whole number is its own floor")]
fn digit_text(digits: &[char], remainder: f64) -> String {
    let digit = if remainder >= 0.0 && js_floor(remainder) == remainder {
        u32::try_from(pb2_js_number::to_int32(remainder))
            .ok()
            .and_then(|index| usize::try_from(index).ok())
            .and_then(|index| digits.get(index).copied())
    } else {
        None
    };
    digit.map_or_else(|| String::from(UNDEFINED_TEXT), String::from)
}

/// A number read from the base: each UTF-16 unit's place in the digits
/// (`-1` for a unit that is none), from the last; a leading `-` negates.
#[must_use]
pub fn decode_number(text: &str) -> f64 {
    let digits: Vec<u16> = base_digits()
        .into_iter()
        .filter_map(|digit| u16::try_from(u32::from(digit)).ok())
        .collect();
    let base = count_number(digits.len());
    let units: Vec<u16> = text.encode_utf16().collect();
    let minus = u16::try_from(u32::from(MINUS)).ok();
    let mut value = 0.0;
    let mut power = 0.0;
    let mut first = 0;
    let mut is_negative = false;
    if units.first().copied() == minus {
        first = 1;
        is_negative = true;
    }
    let mut index = units.len();
    while index > first {
        index -= 1;
        let digit = units
            .get(index)
            .and_then(|unit| digits.iter().position(|each| each == unit))
            .map_or(-1.0, count_number);
        value += digit * js_pow(base, power);
        power += 1.0;
    }
    if is_negative {
        return -value;
    }
    value
}

/// A field with its separators escaped: the message separator first,
/// then, for [`Escapes::Both`], the field separator.
#[must_use]
pub fn escape(text: &str, escapes: Escapes) -> String {
    let mut text = String::from(text).replace(MESSAGE_SEPARATOR, MESSAGE_ESCAPE);
    if escapes == Escapes::Both {
        text = text.replace(FIELD_SEPARATOR, FIELD_ESCAPE);
    }
    text
}

/// A field with its escapes read back, in the order [`escape`] writes
/// them.
#[must_use]
pub fn unescape(text: &str, escapes: Escapes) -> String {
    let mut text = String::from(text).replace(MESSAGE_ESCAPE, &String::from(MESSAGE_SEPARATOR));
    if escapes == Escapes::Both {
        text = text.replace(FIELD_ESCAPE, &String::from(FIELD_SEPARATOR));
    }
    text
}

/// `count` flags packed into one number written in the base, flag `i`
/// adding `1 << i`.
///
/// # Errors
/// `None` where the original throws: more than 31 flags.
pub fn pack_flags(mut flag: impl FnMut(f64) -> Option<bool>, count: f64) -> Option<String> {
    if count > MAX_FLAGS {
        return None;
    }
    let mut number = 0.0;
    let mut index = 0.0;
    while index < count {
        if flag(index)? {
            number += js_pow(2.0, index);
        }
        index += 1.0;
    }
    Some(encode_number(number, true))
}

/// The flags of a packed number, each given to `each` with its index in
/// order (`(number & 1 << i) > 0`).
///
/// # Errors
/// `None` where the original throws (more than 31 flags) or `each`
/// stops.
pub fn unpack_flags(
    text: &str,
    mut each: impl FnMut(f64, bool) -> Option<()>,
    count: f64,
) -> Option<()> {
    if count > MAX_FLAGS {
        return None;
    }
    let number = pb2_js_number::to_int32(decode_number(text));
    let mut index = 0.0;
    while index < count {
        let shift = u32::try_from(pb2_js_number::to_int32(index)).ok()?;
        let bit = 1_i32.checked_shl(shift).unwrap_or_default();
        each(index, (number & bit) > 0)?;
        index += 1.0;
    }
    Some(())
}
