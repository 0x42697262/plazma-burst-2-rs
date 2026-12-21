//! Array slots named by JavaScript numbers.
use pb2_js_number::to_int32;

/// Array slot named by a number, or `None` where the original property
/// lookup would not address an array element.
#[must_use]
#[expect(
    clippy::float_cmp,
    reason = "Only an exact integer names an array element"
)]
pub fn slot(value: f64) -> Option<usize> {
    let whole = u32::try_from(to_int32(value)).ok()?;
    if f64::from(whole) == value {
        return usize::try_from(whole).ok();
    }
    None
}

/// Number value of an array index, as the original loop variables hold it.
#[must_use]
pub fn index_value(index: usize) -> Option<f64> {
    u32::try_from(index).ok().map(f64::from)
}
