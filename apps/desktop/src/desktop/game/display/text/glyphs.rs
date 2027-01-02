//! A glyph's mask as the pinned browser's Skia makes it from a web font
//! (its Fontations backend): its hinted outline as `pb2_text` reads it
//! ([`pb2_text::outline`]), its bounds those of all its points rounded out
//! (`SaturateGlyphBounds`), and its alphas the analytic antialiasing of
//! the path moved by minus the mask's corner, by the nonzero winding rule
//! (`GenerateImageFromPath` into an A8 mask, which starts empty, so each
//! alpha is the coverage itself).
use crate::desktop::game::display::sampling::coverage::{Segment, Shape, segments_coverage};
use num_traits::ToPrimitive;
use pb2_text::outline::{Verb, points, rounded_bounds};

/// A glyph's mask: its corner relative to the glyph's origin, its size
/// and its alphas, row by row.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct GlyphMask {
    /// `fLeft`, `fTop`.
    pub(crate) corner: (i32, i32),
    /// `fWidth`, `fHeight`.
    pub(crate) size: (i32, i32),
    /// The alphas.
    pub(crate) alphas: Vec<u8>,
}

/// `SkPathEdgeIter`: the edges of `verbs`, each moved by `shift`, a
/// closing line where a contour does not end at its start.
pub(crate) fn segments(verbs: &[Verb], shift: (f32, f32)) -> Vec<Segment> {
    let moved = |(horizontal, vertical): (f32, f32)| (horizontal + shift.0, vertical + shift.1);
    let mut found = Vec::new();
    let mut start = None;
    let mut current = (0.0, 0.0);
    let close = |found: &mut Vec<Segment>, start: Option<(f32, f32)>, current: (f32, f32)| {
        if let Some(first) = start
            && first != current
        {
            found.push(Segment::Line([current, first]));
        }
    };
    for verb in verbs {
        match verb {
            Verb::Move(point) => {
                close(&mut found, start, current);
                start = Some(moved(*point));
                current = moved(*point);
            }
            Verb::Line(point) => {
                let point = moved(*point);
                found.push(Segment::Line([current, point]));
                current = point;
            }
            Verb::Quadratic(control, point) => {
                let point = moved(*point);
                found.push(Segment::Quadratic([current, moved(*control), point]));
                current = point;
            }
            Verb::Cubic(first, second, point) => {
                let point = moved(*point);
                found.push(Segment::Cubic([
                    current,
                    moved(*first),
                    moved(*second),
                    point,
                ]));
                current = point;
            }
            Verb::Close => {
                close(&mut found, start, current);
                start = None;
            }
        }
    }
    close(&mut found, start, current);
    found
}

/// Skia's `SkFontPriv::StdFakeBoldScale` interpolation endpoints (`9..=36` px).
const FAKE_BOLD_KEYS: (f32, f32) = (9.0, 36.0);
const FAKE_BOLD_VALUES: (f32, f32) = (1.0 / 24.0, 1.0 / 32.0);

/// Stroke width (`text_size * StdFakeBoldScale(text_size)`) used by Skia's
/// synthetic bold path stroking.
pub(crate) fn fake_bold_stroke_width(size: f32) -> f32 {
    if size <= FAKE_BOLD_KEYS.0 {
        return size * FAKE_BOLD_VALUES.0;
    }
    if size >= FAKE_BOLD_KEYS.1 {
        return size * FAKE_BOLD_VALUES.1;
    }
    let ratio = (size - FAKE_BOLD_KEYS.0) / (FAKE_BOLD_KEYS.1 - FAKE_BOLD_KEYS.0);
    let scale = FAKE_BOLD_VALUES.0 + ratio * (FAKE_BOLD_VALUES.1 - FAKE_BOLD_VALUES.0);
    size * scale
}

/// The synthetic-bold mask of a glyph (`kStrokeAndFill_Style` with
/// `stroke_width = fake_bold_stroke_width(size)`), `None` without ink.
pub(crate) fn bold_glyph_mask(verbs: &[Verb], size: f32) -> Option<GlyphMask> {
    let stroke_width = fake_bold_stroke_width(size);
    let mut builder = tiny_skia::PathBuilder::new();
    for verb in verbs {
        match *verb {
            Verb::Move((px, py)) => builder.move_to(px, py),
            Verb::Line((px, py)) => builder.line_to(px, py),
            Verb::Quadratic((cx, cy), (px, py)) => builder.quad_to(cx, cy, px, py),
            Verb::Cubic((c1x, c1y), (c2x, c2y), (px, py)) => {
                builder.cubic_to(c1x, c1y, c2x, c2y, px, py);
            }
            Verb::Close => builder.close(),
        }
    }
    let path = builder.finish()?;
    let bounds = path.bounds();
    let pad = stroke_width.ceil();
    let left = (bounds.left() - pad).floor().to_i32()?;
    let top = (bounds.top() - pad).floor().to_i32()?;
    let right = (bounds.right() + pad).ceil().to_i32()?;
    let bottom = (bounds.bottom() + pad).ceil().to_i32()?;
    let width = u32::try_from(right - left).ok()?;
    let height = u32::try_from(bottom - top).ok()?;
    if width == 0 || height == 0 {
        return None;
    }
    let mut canvas = tiny_skia::Pixmap::new(width, height)?;
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(u8::MAX, u8::MAX, u8::MAX, u8::MAX);
    paint.anti_alias = true;
    let transform = tiny_skia::Transform::from_translate(-left.to_f32()?, -top.to_f32()?);
    canvas.fill_path(&path, &paint, tiny_skia::FillRule::Winding, transform, None);
    let stroke = tiny_skia::Stroke {
        width: stroke_width,
        miter_limit: 4.0,
        line_cap: tiny_skia::LineCap::Butt,
        line_join: tiny_skia::LineJoin::Miter,
        dash: None,
    };
    canvas.stroke_path(&path, &paint, &stroke, transform, None);
    let width_usize = usize::try_from(width).ok()?;
    let height_usize = usize::try_from(height).ok()?;
    let mut min_col = width_usize;
    let mut min_row = height_usize;
    let mut max_col = 0_usize;
    let mut max_row = 0_usize;
    let mut combined = vec![0_u8; width_usize * height_usize];
    for (index, (pixel, slot)) in canvas.pixels().iter().zip(combined.iter_mut()).enumerate() {
        let alpha = pixel.alpha();
        *slot = alpha;
        if alpha > 0 {
            let col = index % width_usize;
            let row = index / width_usize;
            min_col = min_col.min(col);
            min_row = min_row.min(row);
            max_col = max_col.max(col);
            max_row = max_row.max(row);
        }
    }
    if min_col > max_col || min_row > max_row {
        return None;
    }
    let trim_w = max_col - min_col + 1;
    let trim_h = max_row - min_row + 1;
    let mut alphas = Vec::with_capacity(trim_w * trim_h);
    for row in min_row..=max_row {
        let start = row * width_usize + min_col;
        if let Some(slice) = combined.get(start..start + trim_w) {
            alphas.extend_from_slice(slice);
        }
    }
    Some(GlyphMask {
        corner: (
            left + i32::try_from(min_col).ok()?,
            top + i32::try_from(min_row).ok()?,
        ),
        size: (i32::try_from(trim_w).ok()?, i32::try_from(trim_h).ok()?),
        alphas,
    })
}

/// The mask of a glyph whose hinted outline is `verbs` (`None` without
/// ink).
pub(crate) fn glyph_mask(verbs: &[Verb]) -> Option<GlyphMask> {
    let (left, top, right, bottom) = rounded_bounds(&points(verbs))?;
    let size = (right - left, bottom - top);
    let shift = (-left.to_f32()?, -top.to_f32()?);
    let moved_points: Vec<(f32, f32)> = points(verbs)
        .into_iter()
        .map(|(horizontal, vertical)| (horizontal + shift.0, vertical + shift.1))
        .collect();
    let bounds = moved_points.iter().fold(
        (
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ),
        |(low_x, low_y, high_x, high_y), (horizontal, vertical)| {
            (
                low_x.min(*horizontal),
                low_y.min(*vertical),
                high_x.max(*horizontal),
                high_y.max(*vertical),
            )
        },
    );
    let mut moved_verbs = verbs.to_vec();
    for verb in &mut moved_verbs {
        let shift_point = |point: &mut (f32, f32)| {
            point.0 += shift.0;
            point.1 += shift.1;
        };
        match verb {
            Verb::Move(point) | Verb::Line(point) => shift_point(point),
            Verb::Quadratic(control, point) => {
                shift_point(control);
                shift_point(point);
            }
            Verb::Cubic(first, second, point) => {
                shift_point(first);
                shift_point(second);
                shift_point(point);
            }
            Verb::Close => {}
        }
    }
    let shape = convexity(&moved_verbs);
    let edges = segments(&moved_verbs, (0.0, 0.0));
    let mut alphas = vec![0; usize::try_from(size.0 * size.1).ok()?];
    let coverage = segments_coverage(
        &edges,
        (moved_points.len(), bounds),
        ((0, 0, size.0, size.1), upright_rectangle(&moved_verbs)),
        shape,
    );
    if let Some(coverage) = coverage {
        for row in 0..size.1 {
            for column in 0..size.0 {
                if let Some(slot) = alphas.get_mut(usize::try_from(row * size.0 + column).ok()?) {
                    *slot = coverage.at(column, row);
                }
            }
        }
    }
    Some(GlyphMask {
        corner: (left, top),
        size,
        alphas,
    })
}

/// `(left, top, right, bottom)` where `verbs` are one contour of four
/// lines along the axes (`isRect`): a move and three lines, the closing
/// line implicit or back to the start.
#[expect(clippy::float_cmp, reason = "Skia compares exactly")]
fn upright_rectangle(verbs: &[Verb]) -> Option<(f32, f32, f32, f32)> {
    let corners: Vec<(f32, f32)> = match verbs {
        [
            Verb::Move(first),
            Verb::Line(second),
            Verb::Line(third),
            Verb::Line(fourth),
            rest @ ..,
        ] => {
            let is_closed = match rest {
                [] | [Verb::Close] => true,
                [Verb::Line(back)] | [Verb::Line(back), Verb::Close] => back == first,
                _ => false,
            };
            if !is_closed {
                return None;
            }
            vec![*first, *second, *third, *fourth]
        }
        _ => return None,
    };
    let [first, second, third, fourth] = corners.as_slice() else {
        return None;
    };
    let along_x =
        first.1 == second.1 && second.0 == third.0 && third.1 == fourth.1 && fourth.0 == first.0;
    let along_y =
        first.0 == second.0 && second.1 == third.1 && third.0 == fourth.0 && fourth.1 == first.1;
    if !along_x && !along_y {
        return None;
    }
    Some((
        first.0.min(third.0),
        first.1.min(third.1),
        first.0.max(third.0),
        first.1.max(third.1),
    ))
}

/// A turn between two directions (`DirChange`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    /// `kLeft_DirChange`.
    Left,
    /// `kRight_DirChange`.
    Right,
    /// `kStraight_DirChange`.
    Straight,
    /// `kBackwards_DirChange`.
    Backwards,
    /// `kUnknown_DirChange`.
    Unknown,
}

/// `Convexicator`: the state of the convexity test of one contour.
#[derive(Debug, Default)]
struct Convexicator {
    /// `fFirstPt`.
    first_point: (f32, f32),
    /// `fFirstVec`.
    first_vector: (f32, f32),
    /// `fLastPt`.
    last_point: (f32, f32),
    /// `fLastVec`.
    last_vector: (f32, f32),
    /// `fExpectedDir`, `None` for `kInvalid_DirChange`.
    expected: Option<Turn>,
    /// `fFirstDirection` is known.
    has_direction: bool,
    /// `fReversals`.
    reversals: i32,
}

impl Convexicator {
    /// `setMovePt`.
    fn set_move(&mut self, point: (f32, f32)) {
        self.first_point = point;
        self.last_point = point;
        self.expected = None;
    }

    /// `addPt`.
    fn add_point(&mut self, point: (f32, f32)) -> bool {
        if self.last_point == point {
            return true;
        }
        let vector = (point.0 - self.last_point.0, point.1 - self.last_point.1);
        if self.first_point == self.last_point
            && self.expected.is_none()
            && self.last_vector == (0.0, 0.0)
        {
            self.last_vector = vector;
            self.first_vector = vector;
        } else if !self.add_vector(vector) {
            return false;
        }
        self.last_point = point;
        true
    }

    /// `directionChange`.
    fn turn(&self, vector: (f32, f32)) -> Turn {
        let cross = self.last_vector.0 * vector.1 - self.last_vector.1 * vector.0;
        if !cross.is_finite() {
            return Turn::Unknown;
        }
        if cross == 0.0 {
            let dot = self.last_vector.0 * vector.0 + self.last_vector.1 * vector.1;
            if dot < 0.0 {
                return Turn::Backwards;
            }
            return Turn::Straight;
        }
        if cross > 0.0 {
            Turn::Right
        } else {
            Turn::Left
        }
    }

    /// `addVec`.
    fn add_vector(&mut self, vector: (f32, f32)) -> bool {
        let turn = self.turn(vector);
        match turn {
            Turn::Left | Turn::Right => {
                match self.expected {
                    None => {
                        self.expected = Some(turn);
                        self.has_direction = true;
                    }
                    Some(expected) if expected != turn => {
                        self.has_direction = false;
                        return false;
                    }
                    Some(_) => {}
                }
                self.last_vector = vector;
                true
            }
            Turn::Straight => true,
            Turn::Backwards => {
                self.last_vector = vector;
                self.reversals += 1;
                self.reversals < 3
            }
            Turn::Unknown => false,
        }
    }

    /// `close`.
    fn close(&mut self) -> bool {
        let first = self.first_point;
        let vector = self.first_vector;
        self.add_point(first) && self.add_vector(vector)
    }
}

/// `sign`: 1 for a negative value.
fn sign(value: f32) -> i32 {
    i32::from(value < 0.0)
}

/// `IsConcaveBySign`: the direction's signs change more than three times.
fn concave_by_sign(points: &[(f32, f32)]) -> bool {
    if points.len() <= 3 {
        return false;
    }
    let Some(first) = points.first().copied() else {
        return false;
    };
    let mut current = first;
    let (mut changes_x, mut changes_y) = (0, 0);
    let (mut last_x, mut last_y) = (2, 2);
    let mut check = |point: (f32, f32), current: &mut (f32, f32)| {
        let vector = (point.0 - current.0, point.1 - current.1);
        if vector != (0.0, 0.0) {
            if !vector.0.is_finite() || !vector.1.is_finite() {
                return true;
            }
            let (sign_x, sign_y) = (sign(vector.0), sign(vector.1));
            changes_x += i32::from(sign_x != last_x);
            changes_y += i32::from(sign_y != last_y);
            if changes_x > 3 || changes_y > 3 {
                return true;
            }
            last_x = sign_x;
            last_y = sign_y;
        }
        *current = point;
        false
    };
    for point in points.iter().skip(1) {
        if check(*point, &mut current) {
            return true;
        }
    }
    check(first, &mut current)
}

/// `ComputeConvexity`: [`Shape::Convex`] for one convex contour.
pub(crate) fn convexity(verbs: &[Verb]) -> Shape {
    let mut trimmed = verbs;
    while let Some((Verb::Move(_), rest)) = trimmed.split_last() {
        trimmed = rest;
    }
    if trimmed.is_empty() {
        return Shape::Convex;
    }
    if concave_by_sign(&points(trimmed)) {
        return Shape::Concave;
    }
    let mut contours = 0;
    let mut needs_close = false;
    let mut state = Convexicator::default();
    for verb in trimmed {
        if contours == 0 {
            if let Verb::Move(point) = verb {
                state.set_move(*point);
            } else {
                contours += 1;
                needs_close = true;
            }
        }
        match contours {
            1 => match verb {
                Verb::Close | Verb::Move(_) => {
                    if !state.close() {
                        return Shape::Concave;
                    }
                    needs_close = false;
                    contours += 1;
                }
                Verb::Line(point) => {
                    if !state.add_point(*point) {
                        return Shape::Concave;
                    }
                }
                Verb::Quadratic(control, point) => {
                    if !state.add_point(*control) || !state.add_point(*point) {
                        return Shape::Concave;
                    }
                }
                Verb::Cubic(first, second, point) => {
                    if !state.add_point(*first)
                        || !state.add_point(*second)
                        || !state.add_point(*point)
                    {
                        return Shape::Concave;
                    }
                }
            },
            0 => {}
            _ => {
                if !matches!(verb, Verb::Move(_)) {
                    return Shape::Concave;
                }
            }
        }
    }
    if needs_close && !state.close() {
        return Shape::Concave;
    }
    if !state.has_direction && state.reversals >= 3 {
        return Shape::Concave;
    }
    Shape::Convex
}
