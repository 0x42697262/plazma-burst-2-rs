//! `number_to_string` against `String(number)` as Node prints it.

use pb2_game::number_text::number_to_string;

/// Each number and `node -e 'console.log(String(number))'`.
const EXPECTED: [(f64, &str); 21] = [
    (0.0, "0"),
    (-0.0, "0"),
    (1.0, "1"),
    (-1.5, "-1.5"),
    (0.1, "0.1"),
    (100.0, "100"),
    (1e21, "1e+21"),
    (1e-7, "1e-7"),
    (123_456_789_012_345_680_000.0, "123456789012345680000"),
    (0.000_001, "0.000001"),
    (1.5e-7, "1.5e-7"),
    (f64::NAN, "NaN"),
    (f64::INFINITY, "Infinity"),
    (f64::NEG_INFINITY, "-Infinity"),
    (2.0 / 3.0, "0.6666666666666666"),
    (4.35, "4.35"),
    (0.1 + 0.2, "0.30000000000000004"),
    (1e20, "100000000000000000000"),
    (1.5e300, "1.5e+300"),
    (5e-324, "5e-324"),
    (-123.456, "-123.456"),
];

#[test]
fn numbers_read_as_javascript_writes_them() {
    for (value, text) in EXPECTED {
        assert_eq!(number_to_string(value), text, "value {value:e}");
    }
}
