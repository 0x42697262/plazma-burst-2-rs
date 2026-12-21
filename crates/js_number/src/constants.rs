pub(crate) const HALF: f64 = 0.5;
pub(crate) const FRACTION_BITS: u64 = 52;
pub(crate) const EXPONENT_BIAS: u64 = 1.0_f64.to_bits() >> FRACTION_BITS;
pub(crate) const IMPLICIT_BIT: u64 = 1 << FRACTION_BITS;
pub(crate) const FRACTION_MASK: u64 = IMPLICIT_BIT - 1;
pub(crate) const UNIT_EXPONENT: u64 = EXPONENT_BIAS + FRACTION_BITS;
pub(crate) const WRAP_EXPONENT: u64 = UNIT_EXPONENT + 32;
/// Negative-domain result from the pinned browser in tests/fixtures/geometry.txt.
pub(crate) const NEGATIVE_ROOT: f64 = f64::from_bits(0xfff8_0000_0000_0000);
