//! Numeric bounds and collision processing.

/// Test the lower bound first, even when the bounds are reversed.
///
/// Original: limit, game/scripts/frame2.js:23599–23606
/// Flash: limit, `flash/pb2_re34_fla/MainTimeline.as:21906`
#[must_use]
pub fn limit(lower: f64, value: f64, upper: f64) -> f64 {
    if value < lower {
        return lower;
    }
    if value > upper {
        return upper;
    }
    value
}

/// `value` held between `lower` and `upper`, tested in that order.
///
/// Original: `$M0cО0`, game/scripts/frame2.js:5415–5422
/// Flash: `min_max`
#[must_use]
pub fn min_max(lower: f64, value: f64, upper: f64) -> f64 {
    if value < lower {
        return lower;
    }
    if value > upper {
        return upper;
    }
    value
}

/// Preserve the sign of zero when testing the magnitude.
///
/// Original: `$сTpНО`, game/scripts/frame2.js:5443–5448
/// Flash: `Math_abs`, `flash/pb2_re34_fla/MainTimeline.as:8571`
#[must_use]
pub fn math_abs(number: f64) -> f64 {
    if number < 0.0 {
        return -number;
    }
    number
}

/// Square a numeric argument.
///
/// Original: `$T0oМp`, game/scripts/frame2.js:5450–5453
/// Flash: `Math_pow2`, `flash/pb2_re34_fla/MainTimeline.as:8580`
#[must_use]
pub fn math_pow2(number: f64) -> f64 {
    number * number
}

/// Distance between two world positions.
///
/// Original: `$НOНОН`, game/scripts/frame2.js:6896–6899
/// Flash: `Dist2D`, `flash/pb2_re34_fla/MainTimeline.as:9518`
#[must_use]
pub fn dist2_d(
    first_horizontal: f64,
    first_vertical: f64,
    second_horizontal: f64,
    second_vertical: f64,
) -> f64 {
    pb2_js_number::js_sqrt(
        math_pow2(first_horizontal - second_horizontal)
            + math_pow2(first_vertical - second_vertical),
    )
}

/// Length of a vector.
///
/// Original: `$Н1еHl`, game/scripts/frame2.js:6900–6903
/// Flash: `VectorDist2D`, `flash/pb2_re34_fla/MainTimeline.as:9523`
#[must_use]
pub fn vector_dist2_d(horizontal: f64, vertical: f64) -> f64 {
    pb2_js_number::js_sqrt(horizontal * horizontal + vertical * vertical)
}

/// Read the current reduced physics setting.
///
/// Original: `$IТoHT`, game/scripts/frame2.js:336–345
/// Flash: `GET_LITE_PHYS`, `flash/pb2_re34_fla/MainTimeline.as:5255`
#[must_use]
pub fn get_lite_phys(lite_phys: bool) -> bool {
    lite_phys
}

/// `arr[Math.floor(arr.length*Math.random())]`: one draw picks an element.
/// `None` without a draw; a draw is below 1, so the index is in range.
///
/// Original: `$MОTHА`, game/scripts/frame2.js:7259–7262
pub(crate) fn random_element<Item: Copy>(
    state: &mut crate::contact::State,
    list: &[Item],
) -> Option<Item> {
    let length = crate::atom::index_value(list.len())?;
    let index = pb2_js_number::js_floor(length * state.random()?);
    list.get(crate::atom::slot(index)?).copied()
}

#[cfg(test)]
mod tests {
    use crate::physics::limit;

    #[test]
    fn limit_preserves_comparison_order_and_bits() {
        let payload = f64::from_bits(0x7ff8_0000_1234_5678);
        for (lower, value, upper, expected) in [
            (3.0, 2.0, 1.0, 3.0),
            (1.0, 4.0, 3.0, 3.0),
            (0.0, -0.0, 1.0, -0.0),
            (0.0, payload, 1.0, payload),
        ] {
            assert_eq!(limit(lower, value, upper).to_bits(), expected.to_bits());
        }
    }
}
