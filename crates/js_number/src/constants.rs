pub(crate) const HALF: f64 = 0.5;
pub(crate) const FRACTION_BITS: u64 = 52;
pub(crate) const EXPONENT_BIAS: u64 = 1.0_f64.to_bits() >> FRACTION_BITS;
pub(crate) const IMPLICIT_BIT: u64 = 1 << FRACTION_BITS;
pub(crate) const FRACTION_MASK: u64 = IMPLICIT_BIT - 1;
pub(crate) const UNIT_EXPONENT: u64 = EXPONENT_BIAS + FRACTION_BITS;
pub(crate) const WRAP_EXPONENT: u64 = UNIT_EXPONENT + 32;
/// Negative-domain result from the pinned browser in tests/fixtures/geometry.txt.
pub(crate) const NEGATIVE_ROOT: f64 = f64::from_bits(0xfff8_0000_0000_0000);
/// Smallest magnitude that `Number.prototype.toString` writes without an exponent.
pub(crate) const DECIMAL_LOWER: f64 = 1e-6;
/// Smallest magnitude that `Number.prototype.toString` writes with an exponent again.
pub(crate) const DECIMAL_UPPER: f64 = 1e21;
/// Magnitude of a base whose infinite powers are NaN in ECMAScript.
pub(crate) const UNIT: f64 = 1.0;
/// Radix of the digits `parseInt` reads by default.
pub(crate) const DIGIT_RADIX: u32 = 10;
/// The exponent for which `Math.pow` returns `base * base`.
pub(crate) const SQUARE: f64 = 2.0;
/// The NaN the pinned browser's `Math.pow` gives, whatever NaN came in.
pub(crate) const POWER_NAN: u64 = 0x7ff8_0000_0000_0000;
/// The NaN the pinned browser's `Math.min` and `Math.max` give, x64's
/// default NaN, whatever NaN came in.
pub(crate) const MIN_MAX_NAN: f64 = f64::from_bits(0xfff8_0000_0000_0000);
