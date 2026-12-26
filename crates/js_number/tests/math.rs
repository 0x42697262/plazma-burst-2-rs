//! Compare every `Math` function the game calls, and the number
//! conversions the port carries, with the pinned browser's results in
//! `fixtures/browser-math.txt` and `fixtures/browser-pow-special.txt`
//! (`tools/oracle/browser-math.ts`), bit for bit.
#![no_std]
#![forbid(unsafe_code)]

use pb2_js_number::{
    js_acos, js_asin, js_atan2, js_ceil, js_cos, js_floor, js_max, js_min, js_pow, js_round,
    js_sign, js_sin, js_sqrt, parse_float_of_number, parse_int_of_number, to_int32,
};

const SAMPLES: &str = include_str!("fixtures/browser-math.txt");
const SPECIAL_POWERS: &str = include_str!("fixtures/browser-pow-special.txt");
const HEADER: &str = "schema_version 1";
const WIDTH: usize = 16;
const RADIX: u32 = 16;
/// Rows of `fixtures/browser-math.txt`.
const SAMPLE_ROWS: usize = 32_254;
/// Rows of `fixtures/browser-pow-special.txt`.
const SPECIAL_ROWS: usize = 90;
/// A recorded function of one argument and its port.
type Unary = (&'static str, fn(f64) -> f64);
/// A recorded function of two arguments and its port.
type Binary = (&'static str, fn(f64, f64) -> f64);
/// The functions of one argument and the port each row of theirs checks.
const UNARY: [Unary; 13] = [
    ("sin", js_sin),
    ("cos", js_cos),
    ("asin", js_asin),
    ("acos", js_acos),
    ("sqrt", js_sqrt),
    ("floor", js_floor),
    ("ceil", js_ceil),
    ("round", js_round),
    ("abs", f64::abs),
    ("sign", js_sign),
    ("int32", int32),
    ("parseInt", parse_int_of_number),
    ("parseFloat", parse_float_of_number),
];
/// The functions of two arguments and their ports.
const BINARY: [Binary; 4] = [
    ("atan2", js_atan2),
    ("min", js_min),
    ("max", js_max),
    ("pow", js_pow),
];

/// `value | 0` as a number.
fn int32(value: f64) -> f64 {
    f64::from(to_int32(value))
}

fn number(text: Option<&str>) -> Option<f64> {
    let text = text?;
    if text.len() != WIDTH || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u64::from_str_radix(text, RADIX).ok().map(f64::from_bits)
}

/// The port's result for one row, `None` for a row it cannot read.
fn ported(row: &str) -> Option<(u64, u64)> {
    let mut fields = row.split_ascii_whitespace();
    let name = fields.next()?;
    if let Some((_, function)) = UNARY.iter().find(|(kind, _)| *kind == name) {
        let input = number(fields.next())?;
        let expected = number(fields.next())?;
        return Some((function(input).to_bits(), expected.to_bits()));
    }
    let (_, function) = BINARY.iter().find(|(kind, _)| *kind == name)?;
    let first = number(fields.next())?;
    let second = number(fields.next())?;
    let expected = number(fields.next())?;
    Some((function(first, second).to_bits(), expected.to_bits()))
}

fn check(source: &str, rows: usize) -> Result<(), usize> {
    let mut lines = source.lines();
    assert_eq!(lines.next(), Some(HEADER));
    let mut count = 0_usize;
    for (index, row) in lines.enumerate() {
        let line = index.saturating_add(2);
        let (result, expected) = ported(row).ok_or(line)?;
        if result != expected {
            return Err(line);
        }
        count = count.saturating_add(1);
    }
    assert_eq!(count, rows);
    Ok(())
}

/// Sine, cosine, arc sine and cosine, arc tangent of two values, square
/// root, floor, ceiling, rounding, absolute value, sign, `| 0`,
/// `parseInt`, `parseFloat`, minimum, maximum and power, recorded in
/// Chrome for Testing 156.0.8078.4 on Linux `x86_64` in optimized code.
#[test]
fn browser_math_matches_bits() -> Result<(), usize> {
    check(SAMPLES, SAMPLE_ROWS)
}

/// Powers whose results fall in the overflow and underflow cases of the
/// power routine, where fusing a product or not changes the result.
#[test]
fn special_case_powers_match_browser_bits() -> Result<(), usize> {
    check(SPECIAL_POWERS, SPECIAL_ROWS)
}
