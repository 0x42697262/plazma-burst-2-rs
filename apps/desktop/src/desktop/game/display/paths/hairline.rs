//! Antialiased hairlines as the pinned browser's canvas draws a stroke no
//! wider than a pixel (Skia's `SkScan::AntiHairLineRgn` and
//! `do_anti_hairline`, without a clip): the ends in 26.6 fixed point, the
//! line walked a column (or a row) at a time, each step covering the two
//! pixels the line's center falls between by its fraction, the first and
//! last steps scaled by how much of their pixel the line covers. A line
//! longer than 511 pixels across or down is split in two halves.
use num_traits::ToPrimitive;

/// `SK_FDot6One`.
const DOT6_ONE: i32 = 64;

/// `SK_FDot6Half`.
const DOT6_HALF: i32 = 32;

/// `SK_FixedHalf`.
const FIXED_HALF: i32 = 0x8000;

/// The longest line drawn in one piece, `SkIntToFDot6(511)`.
const LONGEST: i32 = 511 << 6;

/// A full alpha.
const FULL: i32 = 255;

/// The pixels a hairline covers, in drawing order: `(column, row, alpha)`.
pub(crate) type Plots = Vec<(i32, i32, u8)>;

/// `SkScalarToFDot6`: truncated toward zero.
fn to_dot6(value: f32) -> Option<i32> {
    (value * 64.0).trunc().to_i32()
}

/// `SkFDot6Floor`.
const fn dot6_floor(value: i32) -> i32 {
    value >> 6
}

/// `SkFDot6Ceil`.
const fn dot6_ceil(value: i32) -> i32 {
    (value + 63) >> 6
}

/// `fd6_frac`.
const fn dot6_fraction(value: i32) -> i32 {
    value & (DOT6_ONE - 1)
}

/// `SkFixedFloorToInt`.
const fn fixed_floor(value: i32) -> i32 {
    value >> 16
}

/// `fixed_to_alpha`: the high 8 bits of the fraction.
const fn fixed_alpha(value: i32) -> i32 {
    (value >> 8) & 0xFF
}

/// `scale_alpha_by_coverage`.
const fn scaled(value: i32, coverage: i32) -> i32 {
    (value * coverage) >> 6
}

/// `fastfixdiv`.
fn fixed_divide(dividend: i32, divisor: i32) -> i32 {
    dividend.wrapping_shl(16) / divisor
}

/// The alpha as a byte.
fn byte(value: i32) -> u8 {
    u8::try_from(value & 0xFF).unwrap_or(0)
}

/// Which of the four hairline blitters walks a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Walker {
    /// `HLine_SkAntiHairBlitter`.
    Horizontal,
    /// `Horish_SkAntiHairBlitter`.
    MostlyHorizontal,
    /// `VLine_SkAntiHairBlitter`.
    Vertical,
    /// `Vertish_SkAntiHairBlitter`.
    MostlyVertical,
}

impl Walker {
    /// `drawCap`: one step scaled by `coverage`, the next place returned.
    fn cap(self, plots: &mut Plots, step: i32, place: i32, slope: i32, coverage: i32) -> i32 {
        let moved = place + FIXED_HALF;
        let near = fixed_floor(moved);
        let alpha = fixed_alpha(moved);
        match self {
            Self::Horizontal => {
                let lower = scaled(alpha, coverage);
                if lower != 0 {
                    plots.push((step, near, byte(lower)));
                }
                let upper = scaled(FULL - alpha, coverage);
                if upper != 0 {
                    plots.push((step, near - 1, byte(upper)));
                }
                moved - FIXED_HALF
            }
            Self::MostlyHorizontal => {
                plots.push((step, near - 1, byte(scaled(FULL - alpha, coverage))));
                plots.push((step, near, byte(scaled(alpha, coverage))));
                moved + slope - FIXED_HALF
            }
            Self::Vertical => {
                let right = scaled(alpha, coverage);
                if right != 0 {
                    plots.push((near, step, byte(right)));
                }
                let left = scaled(FULL - alpha, coverage);
                if left != 0 {
                    plots.push((near - 1, step, byte(left)));
                }
                moved - FIXED_HALF
            }
            Self::MostlyVertical => {
                plots.push((near - 1, step, byte(scaled(FULL - alpha, coverage))));
                plots.push((near, step, byte(scaled(alpha, coverage))));
                moved + slope - FIXED_HALF
            }
        }
    }

    /// `drawLine`: the steps from `start` to `stop`, the next place
    /// returned.
    fn line(self, plots: &mut Plots, (start, stop): (i32, i32), place: i32, slope: i32) -> i32 {
        let mut moved = place + FIXED_HALF;
        match self {
            Self::Horizontal | Self::Vertical => {
                let near = fixed_floor(moved);
                let alpha = fixed_alpha(moved);
                for step in start..stop {
                    if alpha != 0 {
                        plots.push(self.oriented(step, near, alpha));
                    }
                }
                let other = FULL - alpha;
                for step in start..stop {
                    if other != 0 {
                        plots.push(self.oriented(step, near - 1, other));
                    }
                }
            }
            Self::MostlyHorizontal | Self::MostlyVertical => {
                for step in start..stop {
                    let near = fixed_floor(moved);
                    let alpha = fixed_alpha(moved);
                    plots.push(self.oriented(step, near - 1, FULL - alpha));
                    plots.push(self.oriented(step, near, alpha));
                    moved += slope;
                }
            }
        }
        moved - FIXED_HALF
    }

    /// The pixel of step `step` at `across` (a row for the horizontal
    /// walkers, a column for the vertical ones).
    fn oriented(self, step: i32, across: i32, alpha: i32) -> (i32, i32, u8) {
        match self {
            Self::Horizontal | Self::MostlyHorizontal => (step, across, byte(alpha)),
            Self::Vertical | Self::MostlyVertical => (across, step, byte(alpha)),
        }
    }
}

/// The coverages of the first and last steps of a line from `start` to
/// `end` along its walk, over the pixels `first` to `last`: the line's
/// length within a single pixel, else what each end covers of its pixel.
fn end_coverages((first, last): (i32, i32), (start, end): (i32, i32)) -> (i32, i32) {
    if last - first == 1 {
        (end - start, 0)
    } else {
        (DOT6_ONE - dot6_fraction(start), dot6_fraction(end))
    }
}

/// `do_anti_hairline` without a clip, from `(x0, y0)` to `(x1, y1)` in
/// 26.6 fixed point.
fn anti_hairline(plots: &mut Plots, start: (i32, i32), end: (i32, i32)) {
    let ((mut x0, mut y0), (mut x1, mut y1)) = (start, end);
    if [x0, y0, x1, y1].contains(&i32::MIN) {
        return;
    }
    if (x1 - x0).abs() > LONGEST || (y1 - y0).abs() > LONGEST {
        let half = ((x0 >> 1) + (x1 >> 1), (y0 >> 1) + (y1 >> 1));
        anti_hairline(plots, (x0, y0), half);
        anti_hairline(plots, half, (x1, y1));
        return;
    }
    let (walker, first, last, place, slope, coverages);
    if (x1 - x0).abs() > (y1 - y0).abs() {
        if x0 > x1 {
            std::mem::swap(&mut x0, &mut x1);
            std::mem::swap(&mut y0, &mut y1);
        }
        first = dot6_floor(x0);
        last = dot6_ceil(x1);
        if y0 == y1 {
            slope = 0;
            walker = Walker::Horizontal;
            place = y0.wrapping_shl(10);
        } else {
            slope = fixed_divide(y1 - y0, x1 - x0);
            let to_center = DOT6_HALF - dot6_fraction(x0);
            place = y0.wrapping_shl(10) + ((slope * to_center + DOT6_HALF) >> 6);
            walker = Walker::MostlyHorizontal;
        }
        coverages = end_coverages((first, last), (x0, x1));
    } else {
        if y0 > y1 {
            std::mem::swap(&mut x0, &mut x1);
            std::mem::swap(&mut y0, &mut y1);
        }
        first = dot6_floor(y0);
        last = dot6_ceil(y1);
        if x0 == x1 {
            if y0 == y1 {
                return;
            }
            slope = 0;
            walker = Walker::Vertical;
            place = x0.wrapping_shl(10);
        } else {
            slope = fixed_divide(x1 - x0, y1 - y0);
            let to_center = DOT6_HALF - dot6_fraction(y0);
            place = x0.wrapping_shl(10) + ((slope * to_center + DOT6_HALF) >> 6);
            walker = Walker::MostlyVertical;
        }
        coverages = end_coverages((first, last), (y0, y1));
    }
    let (start_coverage, stop_coverage) = coverages;
    let mut place = walker.cap(plots, first, place, slope, start_coverage);
    let next = first + 1;
    let full_spans = last - next - i32::from(stop_coverage > 0);
    if full_spans > 0 {
        place = walker.line(plots, (next, next + full_spans), place, slope);
    }
    if stop_coverage > 0 {
        walker.cap(plots, last - 1, place, slope, stop_coverage);
    }
}

/// `SkScan::AntiHairLineRgn` of the line from `start` to `end` in the
/// device's pixels, without a clip: the pixels it covers in order.
pub(crate) fn hairline(start: (f32, f32), end: (f32, f32)) -> Option<Plots> {
    let mut plots = Plots::new();
    anti_hairline(
        &mut plots,
        (to_dot6(start.0)?, to_dot6(start.1)?),
        (to_dot6(end.0)?, to_dot6(end.1)?),
    );
    Some(plots)
}
