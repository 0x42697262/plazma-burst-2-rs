//! A glyph's outline as the pinned browser's Skia reads it from a web
//! font (its Fontations backend): the font's outline at the size through
//! Skrifa's hinting (the font's own hinting engine, `Engine::AutoFallback`,
//! smooth normal target, symmetric rendering, as `make_hinting_instance`
//! asks for `SkFontHinting::kNormal`), its `y` turned downwards
//! (`VerbsPointsPen`), its bounds those of all its points rounded out
//! (`SaturateGlyphBounds`), and the advance the hinting adjusted.
use num_traits::ToPrimitive;
use skrifa::outline::{
    DrawSettings, Engine, HintingInstance, HintingOptions, OutlinePen, SmoothMode, Target,
};
use skrifa::prelude::{LocationRef, Size};
use skrifa::{FontRef, GlyphId, MetadataProvider};

/// The verbs of a path as the pen writes them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Verb {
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
#[must_use]
pub fn hinting(font: &FontRef<'_>, size: f32) -> Option<HintingInstance> {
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
#[must_use]
pub fn path(font: &FontRef<'_>, glyph: u32, instance: &HintingInstance) -> Option<Vec<Verb>> {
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
#[must_use]
pub fn hinted_advance(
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
#[must_use]
pub fn points(verbs: &[Verb]) -> Vec<(f32, f32)> {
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

/// `SkRect::roundOut` of the bounds of `points`: `None` for no point or an
/// empty rectangle.
#[must_use]
pub fn rounded_bounds(points: &[(f32, f32)]) -> Option<(i32, i32, i32, i32)> {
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
#[must_use]
pub fn glyph_bounds(
    font: &FontRef<'_>,
    glyph: u32,
    instance: &HintingInstance,
) -> Option<(i32, i32, i32, i32)> {
    rounded_bounds(&points(&path(font, glyph, instance)?))
}
