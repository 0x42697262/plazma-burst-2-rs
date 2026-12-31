//! The rectangles the browser measures text with: `gfx::RectF`, an origin
//! and a size in single precision whose sides clamp to 0 below a trivial
//! length, and Blink's `GlyphBoundsAccumulator`, which unites the glyphs
//! of a run.

/// `SizeF::kTrivial`: a side at or below eight float epsilons is 0.
const TRIVIAL: f32 = 8.0 * f32::EPSILON;

/// `std::min(first, second)`: the second where it is below the first,
/// else the first.
fn cpp_min(first: f32, second: f32) -> f32 {
    if second < first {
        second
    } else {
        first
    }
}

/// `std::max(first, second)`: the second where the first is below it,
/// else the first.
fn cpp_max(first: f32, second: f32) -> f32 {
    if first < second {
        second
    } else {
        first
    }
}

/// `SizeF::clamp`.
fn clamp(side: f32) -> f32 {
    if side > TRIVIAL {
        side
    } else {
        0.0
    }
}

/// `SizeF::next`: the float after the side (at least the trivial length).
fn next(side: f32) -> f32 {
    let from = cpp_max(TRIVIAL, side);
    f32::from_bits(from.to_bits() + 1)
}

/// `gfx::RectF`: an origin and a size, the size clamped.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RectF {
    /// `x()`.
    horizontal: f32,
    /// `y()`.
    vertical: f32,
    /// `width()`.
    width: f32,
    /// `height()`.
    height: f32,
}

impl RectF {
    /// `RectF(x, y, width, height)`.
    #[must_use]
    pub fn new(horizontal: f32, vertical: f32, width: f32, height: f32) -> Self {
        Self {
            horizontal,
            vertical,
            width: clamp(width),
            height: clamp(height),
        }
    }

    /// `SkRectToRectF` of a rectangle of four sides: its corner and its
    /// sides' differences.
    #[must_use]
    pub fn from_sides(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self::new(left, top, right - left, bottom - top)
    }

    /// `x()`.
    #[must_use]
    pub fn x(&self) -> f32 {
        self.horizontal
    }

    /// `y()`.
    #[must_use]
    pub fn y(&self) -> f32 {
        self.vertical
    }

    /// `right()`: `x() + width()`.
    #[must_use]
    pub fn right(&self) -> f32 {
        self.horizontal + self.width
    }

    /// `bottom()`: `y() + height()`.
    #[must_use]
    pub fn bottom(&self) -> f32 {
        self.vertical + self.height
    }

    /// `IsEmpty()`: a side is 0.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.width == 0.0 || self.height == 0.0
    }

    /// `Outset(gfx::OutsetsF().set_left(left))`: the left side moves
    /// `left` further left, the width growing by it.
    pub fn outset_left(&mut self, left: f32) {
        *self = Self::new(
            self.horizontal - left,
            self.vertical,
            self.width + left,
            self.height,
        );
    }

    /// `Offset(horizontal, vertical)`: the origin moves.
    pub fn offset(&mut self, horizontal: f32, vertical: f32) {
        self.horizontal += horizontal;
        self.vertical += vertical;
    }

    /// `Union(rect)`: an empty rectangle takes the one given, even an
    /// empty one; an empty one given is left out; otherwise
    /// [`RectF::union_even_if_empty`].
    pub fn union(&mut self, rect: Self) {
        if self.is_empty() {
            *self = rect;
            return;
        }
        if rect.is_empty() {
            return;
        }
        self.union_even_if_empty(rect);
    }

    /// `UnionEvenIfEmpty(rect)`: the smallest and largest sides, the size
    /// their differences, grown to the next float where the right or
    /// bottom side falls short of them.
    pub fn union_even_if_empty(&mut self, rect: Self) {
        let left = cpp_min(self.x(), rect.x());
        let top = cpp_min(self.y(), rect.y());
        let right = cpp_max(self.right(), rect.right());
        let bottom = cpp_max(self.bottom(), rect.bottom());
        *self = Self::new(left, top, right - left, bottom - top);
        if self.right() < right && self.width < f32::MAX {
            self.width = next(self.width);
        }
        if self.bottom() < bottom && self.height < f32::MAX {
            self.height = next(self.height);
        }
    }
}

/// `GlyphBoundsAccumulator<true>` of a horizontal run: the smallest and
/// largest sides of its glyphs' rectangles, all 0 at first.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GlyphBoundsAccumulator {
    /// `min_x`.
    min_x: f32,
    /// `max_x`.
    max_x: f32,
    /// `min_y`.
    min_y: f32,
    /// `max_y`.
    max_y: f32,
}

impl GlyphBoundsAccumulator {
    /// `Unite(bounds_for_glyph, origin, glyph_offset)`: an empty
    /// rectangle is left out; the rectangle moves by its origin in the run,
    /// then by the glyph's offset; the first one (while the horizontal
    /// sides are both 0) sets the sides, a later one widens them.
    pub fn unite(&mut self, bounds_for_glyph: RectF, origin: f32, glyph_offset: (f32, f32)) {
        if bounds_for_glyph.is_empty() {
            return;
        }
        let mut moved = bounds_for_glyph;
        moved.horizontal += origin;
        moved.offset(glyph_offset.0, glyph_offset.1);
        if self.min_x == 0.0 && self.max_x == 0.0 {
            self.min_x = moved.x();
            self.max_x = moved.right();
            self.min_y = moved.y();
            self.max_y = moved.bottom();
        } else {
            self.min_x = cpp_min(self.min_x, moved.x());
            self.max_x = cpp_max(self.max_x, moved.right());
            self.min_y = cpp_min(self.min_y, moved.y());
            self.max_y = cpp_max(self.max_y, moved.bottom());
        }
    }

    /// `BuildBounds()` of a horizontal run: the rectangle of the sides.
    #[must_use]
    pub fn build_bounds(self) -> RectF {
        RectF::new(
            self.min_x,
            self.min_y,
            self.max_x - self.min_x,
            self.max_y - self.min_y,
        )
    }
}

/// `_mm_min_ps` of one lane, `hwy::Min` on x86: the first where it is
/// smaller, else the second.
fn lane_min(first: f32, second: f32) -> f32 {
    if first < second {
        first
    } else {
        second
    }
}

/// `_mm_max_ps` of one lane, `hwy::Max` on x86: the first where it is
/// larger, else the second.
fn lane_max(first: f32, second: f32) -> f32 {
    if first > second {
        first
    } else {
        second
    }
}

/// The lanes of one of the accumulator's four vectors.
type Lanes = [f32; VectorizedGlyphBoundsAccumulator::STRIDE];

/// `hwy::ReduceMin` or `hwy::ReduceMax` (`pick`) of four lanes: the
/// lanes against their halves swapped, then the first two against each
/// other.
fn reduce(lanes: Lanes, pick: fn(f32, f32) -> f32) -> f32 {
    let [first, second, third, fourth] = lanes;
    pick(pick(first, third), pick(second, fourth))
}

/// `VectorizedGlyphBoundsAccumulator<true>`, which `ComputeRunInkBounds`
/// takes for a run of [`VectorizedGlyphBoundsAccumulator::THRESHOLD`]
/// glyphs or more where the build defines
/// `USE_SIMD_FOR_COMPUTING_GLYPH_BOUNDS` (`shape_result.h`: on x86-64 and
/// arm64, the pinned browser's): four lanes of each side, each starting
/// at the largest or the lowest float, the glyphs united four at a time
/// (an empty one leaving its lane as it was), the last ones one at a time
/// into the first lane, and the lanes reduced at the end, the result all
/// 0 where a side kept its start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VectorizedGlyphBoundsAccumulator {
    /// `min_x1` to `min_x4`.
    min_x: Lanes,
    /// `min_y1` to `min_y4`.
    min_y: Lanes,
    /// `max_x1` to `max_x4`.
    max_x: Lanes,
    /// `max_y1` to `max_y4`.
    max_y: Lanes,
}

impl Default for VectorizedGlyphBoundsAccumulator {
    fn default() -> Self {
        Self {
            min_x: [f32::MAX; Self::STRIDE],
            min_y: [f32::MAX; Self::STRIDE],
            max_x: [f32::MIN; Self::STRIDE],
            max_y: [f32::MIN; Self::STRIDE],
        }
    }
}

impl VectorizedGlyphBoundsAccumulator {
    /// `kStride`: the glyphs united at once.
    pub const STRIDE: usize = 4;

    /// `kVectorizationThreshold`: the fewest glyphs of a run measured
    /// this way.
    pub const THRESHOLD: usize = 16;

    /// `Unite4`: lane `n` takes glyph `n`'s rectangle moved by its origin
    /// and offset, where it is not empty.
    pub fn unite4(&mut self, glyphs: [(RectF, f32, (f32, f32)); Self::STRIDE]) {
        for (lane, (rectangle, origin, (offset_x, offset_y))) in glyphs.into_iter().enumerate() {
            let left = rectangle.x() + origin + offset_x;
            let top = rectangle.y() + offset_y;
            let is_empty = lane_min(rectangle.width, rectangle.height) == 0.0;
            let (left, top, right, bottom) = if is_empty {
                (f32::MAX, f32::MAX, f32::MIN, f32::MIN)
            } else {
                (left, top, left + rectangle.width, top + rectangle.height)
            };
            let (Some(min_x), Some(min_y), Some(max_x), Some(max_y)) = (
                self.min_x.get_mut(lane),
                self.min_y.get_mut(lane),
                self.max_x.get_mut(lane),
                self.max_y.get_mut(lane),
            ) else {
                continue;
            };
            *min_x = lane_min(*min_x, left);
            *min_y = lane_min(*min_y, top);
            *max_x = lane_max(*max_x, right);
            *max_y = lane_max(*max_y, bottom);
        }
    }

    /// `Unite1`: the first lane takes the rectangle moved by its origin
    /// and offset, unless it is empty (`std::min`, `std::max`).
    pub fn unite1(&mut self, bounds_for_glyph: RectF, origin: f32, glyph_offset: (f32, f32)) {
        if bounds_for_glyph.is_empty() {
            return;
        }
        let mut moved = bounds_for_glyph;
        moved.horizontal += origin;
        moved.offset(glyph_offset.0, glyph_offset.1);
        let [min_x, ..] = &mut self.min_x;
        *min_x = cpp_min(*min_x, moved.x());
        let [max_x, ..] = &mut self.max_x;
        *max_x = cpp_max(*max_x, moved.right());
        let [min_y, ..] = &mut self.min_y;
        *min_y = cpp_min(*min_y, moved.y());
        let [max_y, ..] = &mut self.max_y;
        *max_y = cpp_max(*max_y, moved.bottom());
    }

    /// `BuildBounds()` of a horizontal run: the lanes reduced, all 0 where
    /// one of the sides kept its start (only empty glyphs).
    #[must_use]
    #[expect(
        clippy::float_cmp,
        reason = "The browser compares with its starts exactly"
    )]
    pub fn build_bounds(self) -> RectF {
        let min_x = reduce(self.min_x, lane_min);
        let min_y = reduce(self.min_y, lane_min);
        let max_x = reduce(self.max_x, lane_max);
        let max_y = reduce(self.max_y, lane_max);
        let kept_start =
            min_x == f32::MAX || min_y == f32::MAX || max_x == f32::MIN || max_y == f32::MIN;
        if kept_start {
            return RectF::new(0.0, 0.0, 0.0, 0.0);
        }
        RectF::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }
}
