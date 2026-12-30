//! A glyph's mask as the pinned browser's Skia makes it from a web font
//! (its Fontations backend): the font's outline at the size through
//! Skrifa's hinting (the font's own hinting engine, `Engine::AutoFallback`,
//! smooth normal target, symmetric rendering, as `make_hinting_instance`
//! asks for `SkFontHinting::kNormal`), its `y` turned downwards
//! (`VerbsPointsPen`), its bounds those of all its points rounded out
//! (`SaturateGlyphBounds`), and its alphas the analytic antialiasing of
//! the path moved by minus the mask's corner, by the nonzero winding rule
//! (`GenerateImageFromPath` into an A8 mask, which starts empty, so each
//! alpha is the coverage itself).
use crate::desktop::game::display::sampling::coverage::{Segment, Shape, segments_coverage};
use num_traits::ToPrimitive;
use skrifa::outline::{
    DrawSettings, Engine, HintingInstance, HintingOptions, OutlinePen, SmoothMode, Target,
};
use skrifa::prelude::{LocationRef, Size};
use skrifa::{FontRef, GlyphId, MetadataProvider};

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

/// The verbs of a path as the pen writes them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Verb {
    /// `moveTo`.
    Move((f32, f32)),
    /// `lineTo`.
    Line((f32, f32)),
    /// `quadTo`.
    Quadratic((f32, f32), (f32, f32)),
    /// `cubicTo`.
    Cubic((f32, f32), (f32, f32), (f32, f32)),
    /// `close`.
    Close,
}

/// `VerbsPointsPen`: the outline with `y` negated, a line, curve or close
/// that repeats the current point dropped, a contour's move written only
/// when it is followed by a drawing.
#[derive(Debug, Default)]
struct VerbsPen {
    /// The verbs.
    verbs: Vec<Verb>,
    /// A move has been written for the current contour.
    started: bool,
    /// The current point.
    current: (f32, f32),
}

impl VerbsPen {
    /// `going_to`: the contour's move before its first drawing.
    fn going_to(&mut self, point: (f32, f32)) {
        if !self.started {
            self.started = true;
            self.verbs.push(Verb::Move(self.current));
        }
        self.current = point;
    }
}

impl OutlinePen for VerbsPen {
    fn move_to(&mut self, horizontal: f32, vertical: f32) {
        if self.started {
            self.close();
            self.started = false;
        }
        self.current = (horizontal, -vertical);
    }

    fn line_to(&mut self, horizontal: f32, vertical: f32) {
        let point = (horizontal, -vertical);
        if self.current != point {
            self.going_to(point);
            self.verbs.push(Verb::Line(point));
        }
    }

    fn quad_to(&mut self, control_x: f32, control_y: f32, horizontal: f32, vertical: f32) {
        let control = (control_x, -control_y);
        let point = (horizontal, -vertical);
        if self.current != control || self.current != point {
            self.going_to(point);
            self.verbs.push(Verb::Quadratic(control, point));
        }
    }

    fn curve_to(
        &mut self,
        first_x: f32,
        first_y: f32,
        second_x: f32,
        second_y: f32,
        horizontal: f32,
        vertical: f32,
    ) {
        let first = (first_x, -first_y);
        let second = (second_x, -second_y);
        let point = (horizontal, -vertical);
        if self.current != first || self.current != second || self.current != point {
            self.going_to(point);
            self.verbs.push(Verb::Cubic(first, second, point));
        }
    }

    fn close(&mut self) {
        if matches!(
            self.verbs.last(),
            Some(Verb::Line(_) | Verb::Quadratic(..) | Verb::Cubic(..) | Verb::Move(_))
        ) {
            self.verbs.push(Verb::Close);
        }
    }
}

/// The hinting instance of `font` at `size` pixels, `None` where Skrifa
/// cannot make one.
pub(crate) fn hinting(font: &FontRef<'_>, size: f32) -> Option<HintingInstance> {
    HintingInstance::new(
        &font.outline_glyphs(),
        Size::new(size),
        LocationRef::default(),
        HintingOptions {
            engine: Engine::AutoFallback,
            target: Target::Smooth {
                mode: SmoothMode::Normal,
                symmetric_rendering: true,
                preserve_linear_metrics: false,
            },
        },
    )
    .ok()
}

/// The hinted path of `glyph`, its verbs in pixels with `y` downwards.
fn path(font: &FontRef<'_>, glyph: u32, instance: &HintingInstance) -> Option<Vec<Verb>> {
    let outlines = font.outline_glyphs();
    let outline = outlines.get(GlyphId::new(glyph))?;
    let mut pen = VerbsPen::default();
    outline
        .draw(DrawSettings::hinted(instance, false), &mut pen)
        .ok()?;
    Some(pen.verbs)
}

/// The advance the hinted outline of `glyph` adjusts
/// (`AdjustedMetrics::advance_width`), `None` where the drawing gives
/// none or fails.
pub(crate) fn hinted_advance(
    font: &FontRef<'_>,
    glyph: GlyphId,
    instance: &HintingInstance,
) -> Option<f32> {
    let outlines = font.outline_glyphs();
    let outline = outlines.get(glyph)?;
    let mut pen = VerbsPen::default();
    let metrics = outline
        .draw(DrawSettings::hinted(instance, false), &mut pen)
        .ok()?;
    metrics.advance_width
}

/// Every point of `verbs`, control points included.
pub(crate) fn points(verbs: &[Verb]) -> Vec<(f32, f32)> {
    let mut found = Vec::new();
    for verb in verbs {
        match verb {
            Verb::Move(point) | Verb::Line(point) => found.push(*point),
            Verb::Quadratic(control, point) => found.extend([*control, *point]),
            Verb::Cubic(first, second, point) => found.extend([*first, *second, *point]),
            Verb::Close => {}
        }
    }
    found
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

/// `SkRect::roundOut` of the bounds of `points`: `None` for no point or an
/// empty rectangle.
fn rounded_bounds(points: &[(f32, f32)]) -> Option<(i32, i32, i32, i32)> {
    let first = points.first()?;
    let (left, top, right, bottom) = points.iter().fold(
        (first.0, first.1, first.0, first.1),
        |(left, top, right, bottom), (horizontal, vertical)| {
            (
                left.min(*horizontal),
                top.min(*vertical),
                right.max(*horizontal),
                bottom.max(*vertical),
            )
        },
    );
    if left >= right || top >= bottom {
        return None;
    }
    Some((
        left.floor().to_i32()?,
        top.floor().to_i32()?,
        right.ceil().to_i32()?,
        bottom.ceil().to_i32()?,
    ))
}

/// The bounds of `glyph`'s mask, `(left, top, right, bottom)`, `None` for
/// a glyph without ink.
pub(crate) fn glyph_bounds(
    font: &FontRef<'_>,
    glyph: u32,
    instance: &HintingInstance,
) -> Option<(i32, i32, i32, i32)> {
    rounded_bounds(&points(&path(font, glyph, instance)?))
}

/// The mask of `glyph` (`None` without ink).
pub(crate) fn glyph_mask(
    font: &FontRef<'_>,
    glyph: u32,
    instance: &HintingInstance,
) -> Option<GlyphMask> {
    let verbs = path(font, glyph, instance)?;
    let (left, top, right, bottom) = rounded_bounds(&points(&verbs))?;
    let size = (right - left, bottom - top);
    let shift = (-left.to_f32()?, -top.to_f32()?);
    let moved_points: Vec<(f32, f32)> = points(&verbs)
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
    let mut moved_verbs = verbs.clone();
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
