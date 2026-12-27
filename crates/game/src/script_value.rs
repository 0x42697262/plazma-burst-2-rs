//! JavaScript values that are not always numbers: elements of mixed arrays
//! such as `aio` (`true`, `false`, `-1`, `2`) and `aactive` (`true`,
//! `1000`, holes), properties that stay `undefined` until a network update
//! writes them, and the loose and strict comparisons the original applies
//! to them. Strings reach the simulation only as `lastshot`; their number
//! conversion is [`string_to_number`].
use crate::atom::{ElementKey, slot};
use alloc::vec::Vec;
use core::str::FromStr;

/// `Number(undefined)` as the pinned V8 (Chrome 156.0.8078.4) holds it:
/// a signaling NaN, which arithmetic quiets to `0xFFFE_FFFF_FFF6_FFFF`
/// (`undefined + 1` and `undefined * 2` there). A script cannot tell NaNs
/// apart; the whole-frame samples read their bits through a
/// `Float64Array`, so the translation keeps them. Measured with
/// `tools/oracle/nan-bits.ts` (`Number(undefined)` `fff6fffffff6ffff`, the
/// sum of ten `undefined` properties `fffefffffff6ffff`); `vc_cache[107]`
/// of c1a 13-42-03 holds the latter from tick 123, as a store handler
/// keeps a NaN's bits in an array of doubles; V8's runtime writes the
/// canonical `0x7FF8_0000_0000_0000` there instead, at a store site's
/// first store ([`crate::double_elements`]).
pub const UNDEFINED_NUMBER: f64 = f64::from_bits(0xFFF6_FFFF_FFF6_FFFF);

/// One JavaScript value that is `undefined`, `null`, a boolean or a number.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ScriptValue {
    /// A hole, a missing element or property, or an explicit `undefined`.
    #[default]
    Undefined,
    /// `null`.
    Null,
    /// A boolean.
    Boolean(bool),
    /// A number.
    Number(f64),
}

/// Result of `typeof value` for a [`ScriptValue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeOf {
    /// `"undefined"`.
    Undefined,
    /// `"object"`, which `typeof null` returns.
    Object,
    /// `"boolean"`.
    Boolean,
    /// `"number"`.
    Number,
}

impl ScriptValue {
    /// `Number(value)`: `undefined` is NaN, `null` is 0, a boolean is 0 or 1.
    /// Arithmetic on a value converts it this way first, so `undefined + 1`
    /// is NaN and `null + 1` is 1.
    #[must_use]
    pub fn to_number(self) -> f64 {
        match self {
            Self::Undefined => UNDEFINED_NUMBER,
            Self::Null => 0.0,
            Self::Boolean(flag) => boolean_number(flag),
            Self::Number(value) => value,
        }
    }

    /// `typeof value`.
    #[must_use]
    pub fn type_of(self) -> TypeOf {
        match self {
            Self::Undefined => TypeOf::Undefined,
            Self::Null => TypeOf::Object,
            Self::Boolean(_) => TypeOf::Boolean,
            Self::Number(_) => TypeOf::Number,
        }
    }

    /// `value == other`, the abstract equality of the language: `undefined`
    /// and `null` equal each other and nothing else, a boolean compares as
    /// the number 0 or 1, NaN equals nothing.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "The original compares exactly")]
    pub fn loosely_equals(self, other: Self) -> bool {
        match (self, other) {
            (Self::Undefined | Self::Null, Self::Undefined | Self::Null) => true,
            (Self::Undefined | Self::Null, Self::Boolean(_) | Self::Number(_))
            | (Self::Boolean(_) | Self::Number(_), Self::Undefined | Self::Null) => false,
            (Self::Boolean(first), Self::Boolean(second)) => first == second,
            (Self::Boolean(_) | Self::Number(_), Self::Boolean(_) | Self::Number(_)) => {
                self.to_number() == other.to_number()
            }
        }
    }

    /// `value === other`: equal type and value; NaN equals nothing and
    /// `0 === -0`.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "The original compares exactly")]
    pub fn strictly_equals(self, other: Self) -> bool {
        match (self, other) {
            (Self::Undefined, Self::Undefined) | (Self::Null, Self::Null) => true,
            (Self::Boolean(first), Self::Boolean(second)) => first == second,
            (Self::Number(first), Self::Number(second)) => first == second,
            (Self::Undefined | Self::Null | Self::Boolean(_) | Self::Number(_), _) => false,
        }
    }

    /// `value == undefined`, which is the same test as `value == null`.
    #[must_use]
    pub fn is_loosely_null(self) -> bool {
        self.loosely_equals(Self::Undefined)
    }

    /// `value == number`: a boolean compares as 0 or 1, `undefined` and
    /// `null` equal no number.
    #[must_use]
    pub fn loosely_equals_number(self, number: f64) -> bool {
        self.loosely_equals(Self::Number(number))
    }

    /// `value == true` or `value == false`: both sides compare as numbers.
    #[must_use]
    pub fn loosely_equals_boolean(self, flag: bool) -> bool {
        self.loosely_equals(Self::Boolean(flag))
    }

    /// `value === true` or `value === false`.
    #[must_use]
    pub fn strictly_equals_boolean(self, flag: bool) -> bool {
        self.strictly_equals(Self::Boolean(flag))
    }

    /// `value === number`.
    #[must_use]
    pub fn strictly_equals_number(self, number: f64) -> bool {
        self.strictly_equals(Self::Number(number))
    }

    /// `String(value)`, as `+` with a text writes it: `undefined`, `null`,
    /// `true`, `false`, or the number as [`crate::number_text::number_to_string`]
    /// writes it.
    #[must_use]
    pub fn to_text(self) -> alloc::string::String {
        match self {
            Self::Undefined => alloc::string::String::from(UNDEFINED_TEXT),
            Self::Null => alloc::string::String::from(NULL_TEXT),
            Self::Boolean(true) => alloc::string::String::from(TRUE_TEXT),
            Self::Boolean(false) => alloc::string::String::from(FALSE_TEXT),
            Self::Number(value) => crate::number_text::number_to_string(value),
        }
    }

    /// Truthiness, as `if (value)` and `Boolean(value)` decide it.
    #[must_use]
    pub fn is_truthy(self) -> bool {
        match self {
            Self::Undefined | Self::Null => false,
            Self::Boolean(flag) => flag,
            Self::Number(value) => !(value == 0.0 || value.is_nan()),
        }
    }
}

/// `String(undefined)`.
const UNDEFINED_TEXT: &str = "undefined";

/// `String(null)`.
const NULL_TEXT: &str = "null";

/// `String(true)`.
const TRUE_TEXT: &str = "true";

/// `String(false)`.
const FALSE_TEXT: &str = "false";

/// `Number(flag)`.
fn boolean_number(flag: bool) -> f64 {
    if flag {
        1.0
    } else {
        0.0
    }
}

/// White space and line terminators that `Number(text)` trims: the
/// `StrWhiteSpaceChar` set of ECMA-262, which differs from
/// [`char::is_whitespace`] by U+FEFF (trimmed) and U+0085 (kept).
fn is_number_space(character: char) -> bool {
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

/// `Number(text)`, the `StringToNumber` operation of ECMA-262: trimmed
/// empty text is 0; decimal literals with an optional sign, `Infinity`
/// and the prefixed `0b`, `0o` and `0x` integers convert, rounded to
/// nearest; anything else is NaN.
#[must_use]
pub fn string_to_number(text: &str) -> f64 {
    let trimmed = text.trim_matches(is_number_space);
    if trimmed.is_empty() {
        return 0.0;
    }
    let bytes = trimmed.as_bytes();
    let prefixed = match bytes {
        [b'0', b'x' | b'X', digits @ ..] => Some((digits, 16)),
        [b'0', b'o' | b'O', digits @ ..] => Some((digits, 8)),
        [b'0', b'b' | b'B', digits @ ..] => Some((digits, 2)),
        _ => None,
    };
    if let Some((digits, radix)) = prefixed {
        return radix_integer(digits, radix);
    }
    let unsigned = match bytes {
        [b'+' | b'-', rest @ ..] => rest,
        _ => bytes,
    };
    if unsigned == b"Infinity" {
        let is_negative = bytes.first() == Some(&b'-');
        let infinity = if is_negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
        return infinity;
    }
    if !is_decimal_literal(unsigned) {
        return f64::NAN;
    }
    f64::from_str(trimmed).unwrap_or(f64::NAN)
}

/// Count of leading ASCII digits.
fn digit_count(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count()
}

/// `StrUnsignedDecimalLiteral` without `Infinity`: digits with an optional
/// fraction, or a fraction alone, then an optional exponent.
fn is_decimal_literal(bytes: &[u8]) -> bool {
    let whole = digit_count(bytes);
    let mut rest = bytes.get(whole..).unwrap_or_default();
    let mut fraction = 0;
    if let [b'.', after @ ..] = rest {
        fraction = digit_count(after);
        rest = after.get(fraction..).unwrap_or_default();
    }
    if whole == 0 && fraction == 0 {
        return false;
    }
    if let [b'e' | b'E', after @ ..] = rest {
        let digits = match after {
            [b'+' | b'-', signed @ ..] => signed,
            _ => after,
        };
        let exponent = digit_count(digits);
        return exponent > 0 && exponent == digits.len();
    }
    rest.is_empty()
}

/// Value of one digit in `radix`, `None` for a byte that is not one.
fn digit_value(byte: u8, radix: u32) -> Option<u32> {
    char::from(byte).to_digit(radix)
}

/// A `0b`, `0o` or `0x` integer: the exact value of its digits rounded to
/// the nearest double, ties to even; NaN without digits or with a digit
/// outside the radix.
fn radix_integer(digits: &[u8], radix: u32) -> f64 {
    let bits_per_digit = radix.trailing_zeros();
    let mut bits: Vec<bool> = Vec::new();
    for byte in digits {
        let Some(value) = digit_value(*byte, radix) else {
            return f64::NAN;
        };
        for position in (0..bits_per_digit).rev() {
            let bit = (value >> position) & 1 == 1;
            if bit || !bits.is_empty() {
                bits.push(bit);
            }
        }
    }
    if digits.is_empty() {
        return f64::NAN;
    }
    rounded_binary(&bits)
}

/// Number of significant bits of a double.
const SIGNIFICAND_BITS: usize = 53;

/// Round a big-endian bit string without leading zeros to the nearest
/// double, ties to even.
fn rounded_binary(bits: &[bool]) -> f64 {
    let (kept, dropped) = bits.split_at(bits.len().min(SIGNIFICAND_BITS));
    let mut value = 0.0;
    for bit in kept {
        value = value * 2.0 + boolean_number(*bit);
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

/// `list[key]`: `undefined` where the key names no element.
#[must_use]
pub fn read(list: &[ScriptValue], key: impl ElementKey) -> ScriptValue {
    slot(key)
        .and_then(|index| list.get(index).copied())
        .unwrap_or(ScriptValue::Undefined)
}

/// `list[key]` where the key itself may be `undefined`, as in
/// `aactive[aof[index]]` with an index past the end of `aof`.
#[must_use]
pub fn read_optional(list: &[ScriptValue], key: Option<f64>) -> ScriptValue {
    key.map_or(ScriptValue::Undefined, |number| read(list, number))
}

/// `list[key] = value`, growing the array with holes as the original does.
/// `None` where the key names no element.
pub fn write(list: &mut Vec<ScriptValue>, key: impl ElementKey, value: ScriptValue) -> Option<()> {
    let index = slot(key)?;
    if index >= list.len() {
        list.resize(index.checked_add(1)?, ScriptValue::Undefined);
    }
    *list.get_mut(index)? = value;
    Some(())
}
