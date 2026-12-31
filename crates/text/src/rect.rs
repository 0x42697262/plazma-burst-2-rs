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
