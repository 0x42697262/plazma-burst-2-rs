//! Compare `Math.pow` and `parseInt` ports with values recorded from Node's
//! V8, and `Math.pow` with values recorded in the pinned browser.
#![no_std]
#![forbid(unsafe_code)]

use pb2_js_number::{js_acos, js_asin, js_pow, parse_int_of_number};

const SAMPLES: &str = include_str!("fixtures/node-pow-parse.txt");
const BROWSER_POWERS: &str = include_str!("fixtures/browser-pow.txt");
const ARC_SAMPLES: &str = include_str!("fixtures/browser-asin-acos.txt");
const ARC_SINE: &str = "asin";
const ARC_COSINE: &str = "acos";
const HEADER: &str = "schema_version 1";
const POWER: &str = "pow";
const PARSE: &str = "parse";
const WIDTH: usize = 16;
const RADIX: u32 = 16;

fn number(text: Option<&str>) -> Option<f64> {
    let text = text?;
    if text.len() != WIDTH || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u64::from_str_radix(text, RADIX).ok().map(f64::from_bits)
}

fn rows(
    kind: &'static str,
) -> impl Iterator<Item = (usize, core::str::SplitAsciiWhitespace<'static>)> {
    rows_of(SAMPLES, kind)
}

fn rows_of(
    source: &'static str,
    kind: &'static str,
) -> impl Iterator<Item = (usize, core::str::SplitAsciiWhitespace<'static>)> {
    let mut lines = source.lines();
    assert_eq!(lines.next(), Some(HEADER));
    lines.enumerate().filter_map(move |(index, row)| {
        let mut fields = row.split_ascii_whitespace();
        if fields.next() == Some(kind) {
            return Some((index.saturating_add(2), fields));
        }
        None
    })
}

#[test]
fn powers_match_node_bits() -> Result<(), usize> {
    let mut count = 0_usize;
    for (line, mut fields) in rows(POWER) {
        let base = number(fields.next()).ok_or(line)?;
        let exponent = number(fields.next()).ok_or(line)?;
        let expected = number(fields.next()).ok_or(line)?;
        assert_eq!(
            js_pow(base, exponent).to_bits(),
            expected.to_bits(),
            "line {line}"
        );
        count = count.saturating_add(1);
    }
    assert!(count > 0);
    Ok(())
}

/// Powers recorded in Chrome for Testing 156.0.8078.4 on Linux `x86_64`:
/// special values, exponents of two and one half, results near overflow
/// and underflow, and powers where fdlibm's `pow` differs from the browser.
#[test]
fn powers_match_browser_bits() -> Result<(), usize> {
    let mut count = 0_usize;
    for (line, mut fields) in rows_of(BROWSER_POWERS, POWER) {
        let base = number(fields.next()).ok_or(line)?;
        let exponent = number(fields.next()).ok_or(line)?;
        let expected = number(fields.next()).ok_or(line)?;
        assert_eq!(
            js_pow(base, exponent).to_bits(),
            expected.to_bits(),
            "line {line}"
        );
        count = count.saturating_add(1);
    }
    assert!(count > 0);
    Ok(())
}

#[test]
fn integers_parse_like_node() -> Result<(), usize> {
    let mut count = 0_usize;
    for (line, mut fields) in rows(PARSE) {
        let value = number(fields.next()).ok_or(line)?;
        let expected = number(fields.next()).ok_or(line)?;
        assert_eq!(
            parse_int_of_number(value).to_bits(),
            expected.to_bits(),
            "line {line}"
        );
        count = count.saturating_add(1);
    }
    assert!(count > 0);
    Ok(())
}

/// A recorded kind and the port it checks.
type ArcFunction = (&'static str, fn(f64) -> f64);

#[test]
fn arc_functions_match_browser_bits() -> Result<(), usize> {
    let mut count = 0_usize;
    let functions: [ArcFunction; 2] = [(ARC_SINE, js_asin), (ARC_COSINE, js_acos)];
    for (kind, function) in functions {
        for (line, mut fields) in rows_of(ARC_SAMPLES, kind) {
            let input = number(fields.next()).ok_or(line)?;
            let expected = number(fields.next()).ok_or(line)?;
            if function(input).to_bits() != expected.to_bits() {
                return Err(line);
            }
            count = count.saturating_add(1);
        }
    }
    assert_eq!(count, 2060);
    Ok(())
}
