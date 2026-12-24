//! JavaScript semantics of the mixed values in `pb2_game::script_value`
//! and of `lastshot`, checked against what the language specifies.
#![cfg(feature = "physics")]

use pb2_game::contact::Hit;
use pb2_game::script_text::{parse_int, parse_int_decimal};
use pb2_game::script_value::{ScriptValue, TypeOf, string_to_number};

const UNDEFINED: ScriptValue = ScriptValue::Undefined;
const NULL: ScriptValue = ScriptValue::Null;

fn number(value: f64) -> ScriptValue {
    ScriptValue::Number(value)
}

fn boolean(flag: bool) -> ScriptValue {
    ScriptValue::Boolean(flag)
}

#[test]
fn undefined_and_null_equal_each_other_only() {
    assert!(UNDEFINED.loosely_equals(NULL));
    assert!(NULL.loosely_equals(UNDEFINED));
    assert!(UNDEFINED.loosely_equals(UNDEFINED));
    assert!(!UNDEFINED.loosely_equals(number(0.0)));
    assert!(!NULL.loosely_equals(number(0.0)));
    assert!(!UNDEFINED.loosely_equals(boolean(false)));
    assert!(!NULL.loosely_equals(boolean(false)));
    assert!(!number(f64::NAN).is_loosely_null());
    assert!(UNDEFINED.is_loosely_null());
    assert!(NULL.is_loosely_null());
    assert!(!UNDEFINED.strictly_equals(NULL));
}

#[test]
fn booleans_compare_as_numbers() {
    assert!(boolean(true).loosely_equals_number(1.0));
    assert!(boolean(false).loosely_equals_number(0.0));
    assert!(!boolean(true).loosely_equals_number(2.0));
    assert!(number(1.0).loosely_equals_boolean(true));
    assert!(!number(2.0).loosely_equals_boolean(true));
    assert!(!boolean(true).strictly_equals_number(1.0));
    assert!(boolean(true).strictly_equals_boolean(true));
}

#[test]
fn numbers_follow_ieee_equality() {
    assert!(!number(f64::NAN).loosely_equals(number(f64::NAN)));
    assert!(!number(f64::NAN).strictly_equals(number(f64::NAN)));
    assert!(number(0.0).strictly_equals(number(-0.0)));
    assert!(number(-0.0).loosely_equals_number(0.0));
}

#[test]
fn arithmetic_converts_first() {
    assert!((UNDEFINED.to_number() + 1.0).is_nan());
    assert_eq!((NULL.to_number() + 1.0).to_bits(), 1.0_f64.to_bits());
    assert_eq!(
        (boolean(true).to_number() + 1.0).to_bits(),
        2.0_f64.to_bits()
    );
    assert_eq!(UNDEFINED.to_number().partial_cmp(&0.0), None);
}

#[test]
fn truthiness() {
    assert!(!UNDEFINED.is_truthy());
    assert!(!NULL.is_truthy());
    assert!(!number(0.0).is_truthy());
    assert!(!number(-0.0).is_truthy());
    assert!(!number(f64::NAN).is_truthy());
    assert!(number(-1.0).is_truthy());
    assert!(boolean(true).is_truthy());
}

#[test]
fn type_of() {
    assert_eq!(UNDEFINED.type_of(), TypeOf::Undefined);
    assert_eq!(NULL.type_of(), TypeOf::Object);
    assert_eq!(boolean(false).type_of(), TypeOf::Boolean);
    assert_eq!(number(f64::NAN).type_of(), TypeOf::Number);
}

#[test]
fn empty_string_equals_zero() {
    assert!(Hit::Name(String::new()).loosely_equals_number(0.0));
    assert!(!Hit::Name(String::new()).loosely_equals_number(3.0));
    assert!(Hit::Name(" \n\t".to_owned()).loosely_equals_number(0.0));
    assert!(Hit::Name(" 3 ".to_owned()).loosely_equals_number(3.0));
    assert!(!Hit::Name("head".to_owned()).loosely_equals_number(0.0));
    assert!(Hit::Number(3.0).loosely_equals_number(3.0));
}

#[test]
fn string_conversion_follows_string_to_number() {
    let cases: [(&str, f64); 22] = [
        ("", 0.0),
        ("\u{feff}\u{a0}7\u{2028}", 7.0),
        ("+1.5", 1.5),
        ("-.5", -0.5),
        ("5.", 5.0),
        ("1e3", 1000.0),
        ("1E-2", 0.01),
        ("-Infinity", f64::NEG_INFINITY),
        ("Infinity", f64::INFINITY),
        ("0x10", 16.0),
        ("0XfF", 255.0),
        ("0o17", 15.0),
        ("0b101", 5.0),
        ("-0", -0.0),
        ("0x20000000000001", 9_007_199_254_740_992.0),
        ("0x20000000000003", 9_007_199_254_740_996.0),
        ("0x20000000000002", 9_007_199_254_740_994.0),
        ("00012", 12.0),
        ("1_000", f64::NAN),
        ("\u{85}1", f64::NAN),
        ("-0x10", f64::NAN),
        ("infinity", f64::NAN),
    ];
    for (text, expected) in cases {
        let actual = string_to_number(text);
        assert!(
            actual.to_bits() == expected.to_bits() || (actual.is_nan() && expected.is_nan()),
            "{text:?}: expected {expected}, actual {actual}"
        );
    }
    for text in [
        ".", "e5", "1e", "1.2.3", "0x", "0b2", "NaN", "inf", "+", "1 2",
    ] {
        assert!(string_to_number(text).is_nan(), "{text:?}");
    }
}

/// `parseInt(text, 10)` reads no hexadecimal prefix, as `parseInt(text)`
/// does: `0x10` is 0 and 16; a sign and white space go first.
#[test]
fn a_decimal_parse_int_reads_no_hexadecimal_prefix() {
    assert_eq!(parse_int_decimal("0x10").to_bits(), 0.0_f64.to_bits());
    assert_eq!(parse_int("0x10").to_bits(), 16.0_f64.to_bits());
    assert_eq!(
        parse_int_decimal("  -12px").to_bits(),
        (-12.0_f64).to_bits()
    );
    assert_eq!(parse_int_decimal("-0x5").to_bits(), (-0.0_f64).to_bits());
    assert!(parse_int_decimal("#ff0000").is_nan());
}
