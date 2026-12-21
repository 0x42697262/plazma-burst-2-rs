//! Compare the public numeric operations with frozen browser observations.
#![no_std]
#![forbid(unsafe_code)]

use pb2_js_number::{js_floor, js_round, js_sqrt, to_int32};

const SAMPLES: &str = include_str!("fixtures/numbers.txt");
const GEOMETRY: &str = include_str!("fixtures/geometry.txt");
const HEADER: &str = "schema_version 1";
const COUNT: usize = 64;
const WIDTH: usize = 16;
const RADIX: u32 = 16;

fn bits(text: &str) -> Option<u64> {
    if text.len() != WIDTH || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u64::from_str_radix(text, RADIX).ok()
}

fn check<Output>(
    source: &str,
    parse: impl Fn(&str) -> Option<Output>,
    mut compare: impl FnMut(f64, u64, Output),
) -> Result<(), usize> {
    let mut rows = source.lines();
    assert_eq!(rows.next(), Some(HEADER));
    assert_eq!(rows.clone().count(), COUNT);
    for (index, row) in rows.enumerate() {
        let line = index.saturating_add(1);
        let mut fields = row.split_ascii_whitespace();
        let input = fields.next().and_then(bits).ok_or(line)?;
        let rounded = fields.next().and_then(bits).ok_or(line)?;
        let result = fields.next().and_then(&parse).ok_or(line)?;
        assert_eq!(fields.next(), None);
        compare(f64::from_bits(input), rounded, result);
    }
    Ok(())
}

#[test]
fn rounding_matches_browser_bits() -> Result<(), usize> {
    check(
        SAMPLES,
        |text| text.parse::<i32>().ok(),
        |input, rounded, _| {
            assert_eq!(js_round(input).to_bits(), rounded, "input {input:?}");
        },
    )
}

#[test]
fn signed_conversion_matches_browser_integers() -> Result<(), usize> {
    check(
        SAMPLES,
        |text| text.parse::<i32>().ok(),
        |input, _, signed| {
            assert_eq!(to_int32(input), signed, "input {input:?}");
        },
    )
}

#[test]
fn floors_match_browser_bits() -> Result<(), usize> {
    check(GEOMETRY, bits, |input, floor, _| {
        assert_eq!(js_floor(input).to_bits(), floor, "input {input:?}");
    })
}

#[test]
fn square_roots_match_browser_bits() -> Result<(), usize> {
    check(GEOMETRY, bits, |input, _, root| {
        assert_eq!(js_sqrt(input).to_bits(), root, "input {input:?}");
    })
}
