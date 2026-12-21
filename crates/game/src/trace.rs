//! Segment crossings.
use crate::contact::State;

/// Smaller of two values, preferring the second when they compare unordered
/// or equal, as `(first<second ?first:second)` does.
fn lesser(first: f64, second: f64) -> f64 {
    if first < second {
        first
    } else {
        second
    }
}

/// Larger of two values, preferring the second when they compare unordered
/// or equal, as `(first>second ?first:second)` does.
fn greater(first: f64, second: f64) -> f64 {
    if first > second {
        first
    } else {
        second
    }
}

/// Intersect the segment from the first to the second point with the
/// segment from the third to the fourth point. The line parameter goes to
/// `v` ([`State::vertical_contact`]) and the crossing to `retux` and `retuy`.
/// Both segments are widened by one unit in each axis.
///
/// Original: `$AOIoTO`, game/scripts/frame2.js:19551–19569
/// Flash: `CheckCrossSimple`, `flash/pb2_re34_fla/MainTimeline.as:18002`
///
/// # Quirk
/// The final `return false` follows a nested chain whose innermost body is
/// `return true`; there is no other path to `true`.
#[expect(
    clippy::collapsible_if,
    reason = "Keep the eight original nested boundary tests"
)]
pub fn check_cross_simple(
    state: &mut State,
    first_horizontal: f64,
    first_vertical: f64,
    second_horizontal: f64,
    second_vertical: f64,
    third_horizontal: f64,
    third_vertical: f64,
    fourth_horizontal: f64,
    fourth_vertical: f64,
) -> bool {
    state.vertical_contact = ((first_horizontal - second_horizontal)
        * (third_vertical - second_vertical)
        + (first_vertical - second_vertical) * (second_horizontal - third_horizontal))
        / ((first_vertical - second_vertical) * (fourth_horizontal - third_horizontal)
            - (first_horizontal - second_horizontal) * (fourth_vertical - third_vertical));
    state.retux =
        third_horizontal + (fourth_horizontal - third_horizontal) * state.vertical_contact;
    state.retuy = third_vertical + (fourth_vertical - third_vertical) * state.vertical_contact;
    if lesser(second_horizontal, first_horizontal) - 1.0 <= state.retux {
        if greater(second_horizontal, first_horizontal) + 1.0 >= state.retux {
            if lesser(second_vertical, first_vertical) - 1.0 <= state.retuy {
                if greater(second_vertical, first_vertical) + 1.0 >= state.retuy {
                    if lesser(third_horizontal, fourth_horizontal) - 1.0 <= state.retux {
                        if greater(third_horizontal, fourth_horizontal) + 1.0 >= state.retux {
                            if lesser(third_vertical, fourth_vertical) - 1.0 <= state.retuy {
                                if greater(third_vertical, fourth_vertical) + 1.0 >= state.retuy {
                                    return true;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    false
}
