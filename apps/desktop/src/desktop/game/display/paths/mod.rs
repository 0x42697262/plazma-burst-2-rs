//! Paths as the pinned browser's canvas (Skia's raster backend) fills,
//! strokes and clips them, for the page's `Graphics` that draw shapes:
//!
//! - the points of a path are kept in single precision and mapped by the
//!   transform in single precision, by the transform's kind
//!   (`SkMatrix::mapPoints`: a move, a scale and move, or a full affine
//!   map);
//! - a convex polygon is filled through the analytic antialiasing of
//!   [`crate::desktop::game::display::sampling::coverage`];
//! - a clip (`clip()` after a polygon) is an antialiased mask of its own
//!   (`SkAAClip`), the polygon's coverage over its bounds; what is drawn
//!   under it takes the run blitter (`forceRLE`), and each pixel's
//!   coverage is multiplied by the mask's (`SkMulDiv255Round`);
//! - a stroke one pixel wide under a transform that does not widen it is
//!   a hairline ([`hairline`]), drawn a segment at a time;
//! - black is blended by the legacy black blitter (each channel times
//!   `256 - coverage`, shifted down 8 bits, the coverage added to the
//!   alpha); a linear gradient by the raster pipeline in 16-bit lanes
//!   (`lowp`): each pixel's center mapped back through the gradient's
//!   total matrix, the position clamped, the color `bias + t * factor`
//!   rounded to 8 bits, scaled by the opacity and the coverage
//!   (`(v + 255) / 256`) and laid over the canvas (`srcover` with the
//!   accurate division by 255).
//!
//! Measured with `tools/oracle/path-draw.ts` (a character's health bar):
//! `the_health_bars_match_the_browsers`.
pub(crate) mod gui;
pub(crate) mod hairline;

use crate::desktop::game::display::sampling::coverage::{
    Alphas, Blitting, Segment as CoverageSegment, Shape, path_coverage, polygon_coverage,
    segments_coverage,
};
use crate::desktop::game::display::{Blending, Matrix};
use num_traits::ToPrimitive;
use tiny_skia::{Pixmap, PremultipliedColorU8};

/// A full alpha.
const FULL: u8 = 255;

/// The largest value of a channel as a float.
const CHANNEL_TOP: f32 = 255.0;

/// A transform in single precision as Skia keeps it, `get9`'s first six:
/// `[scaleX, skewX, transX, skewY, scaleY, transY]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Affine {
    /// `fMat[kMScaleX]`.
    scale_x: f32,
    /// `fMat[kMSkewX]`.
    skew_x: f32,
    /// `fMat[kMTransX]`.
    translate_x: f32,
    /// `fMat[kMSkewY]`.
    skew_y: f32,
    /// `fMat[kMScaleY]`.
    scale_y: f32,
    /// `fMat[kMTransY]`.
    translate_y: f32,
}

/// What a transform does, as its type mask says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Nothing.
    Identity,
    /// Moves only.
    Translate,
    /// Scales and moves.
    ScaleTranslate,
    /// Turns or skews.
    Affine,
}

impl Affine {
    /// `matrix` in single precision.
    pub(crate) fn of(matrix: Matrix) -> Option<Self> {
        Some(Self {
            scale_x: matrix.scale_x.to_f32()?,
            skew_x: matrix.skew_x.to_f32()?,
            translate_x: matrix.translate_x.to_f32()?,
            skew_y: matrix.skew_y.to_f32()?,
            scale_y: matrix.scale_y.to_f32()?,
            translate_y: matrix.translate_y.to_f32()?,
        })
    }

    /// The type mask's kind.
    #[expect(clippy::float_cmp, reason = "The type mask compares exactly")]
    fn kind(&self) -> Kind {
        if self.skew_x != 0.0 || self.skew_y != 0.0 {
            return Kind::Affine;
        }
        if self.scale_x != 1.0 || self.scale_y != 1.0 {
            return Kind::ScaleTranslate;
        }
        if self.translate_x != 0.0 || self.translate_y != 0.0 {
            return Kind::Translate;
        }
        Kind::Identity
    }

    /// `mapPoints` of one point.
    pub(crate) fn map(&self, (horizontal, vertical): (f32, f32)) -> (f32, f32) {
        match self.kind() {
            Kind::Identity => (horizontal, vertical),
            Kind::Translate => (horizontal + self.translate_x, vertical + self.translate_y),
            Kind::ScaleTranslate => (
                horizontal * self.scale_x + self.translate_x,
                vertical * self.scale_y + self.translate_y,
            ),
            Kind::Affine => (
                horizontal * self.scale_x + vertical * self.skew_x + self.translate_x,
                vertical * self.scale_y + horizontal * self.skew_y + self.translate_y,
            ),
        }
    }

    /// `SkMatrix::getMaxScale` for an affine matrix without perspective:
    /// the largest singular value of its 2 by 2 linear part.
    fn max_scale(&self) -> f32 {
        match self.kind() {
            Kind::Identity | Kind::Translate => 1.0,
            Kind::ScaleTranslate => self.scale_x.abs().max(self.scale_y.abs()),
            Kind::Affine => {
                let first = self.scale_x * self.scale_x + self.skew_y * self.skew_y;
                let second = self.skew_x * self.skew_x + self.scale_y * self.scale_y;
                let cross = self.scale_x * self.skew_x + self.skew_y * self.scale_y;
                let half_sum = 0.5 * (first + second);
                let half_diff = 0.5 * (first - second);
                let radius = (half_diff * half_diff + cross * cross).sqrt();
                (half_sum + radius).max(0.0).sqrt()
            }
        }
    }

    /// `invert`, `None` where the transform has no finite inverse.
    fn invert(&self) -> Option<Self> {
        match self.kind() {
            Kind::Identity => Some(*self),
            Kind::Translate => Some(Self {
                translate_x: -self.translate_x,
                translate_y: -self.translate_y,
                ..*self
            }),
            Kind::ScaleTranslate => {
                let (inverse_x, inverse_y) = (1.0 / self.scale_x, 1.0 / self.scale_y);
                let inverted = Self {
                    scale_x: inverse_x,
                    scale_y: inverse_y,
                    translate_x: -self.translate_x * inverse_x,
                    translate_y: -self.translate_y * inverse_y,
                    ..*self
                };
                let is_finite = [
                    inverse_x,
                    inverse_y,
                    inverted.translate_x,
                    inverted.translate_y,
                ]
                .iter()
                .all(|value| value.is_finite());
                is_finite.then_some(inverted)
            }
            Kind::Affine => self.invert_affine(),
        }
    }

    /// `sk_inv_determinant` and `ComputeInv` of an affine transform.
    fn invert_affine(&self) -> Option<Self> {
        let wide = |value: f32| f64::from(value);
        let determinant =
            wide(self.scale_x) * wide(self.scale_y) - wide(self.skew_x) * wide(self.skew_y);
        let nearly_zero = NEARLY_ZERO * NEARLY_ZERO * NEARLY_ZERO;
        if determinant.to_f32()?.abs() <= nearly_zero {
            return None;
        }
        let inverse = 1.0 / determinant;
        let cross = |first: f32, second: f32, third: f32, fourth: f32| {
            (wide(first) * wide(second) - wide(third) * wide(fourth)) * inverse
        };
        let inverted = Self {
            scale_x: (wide(self.scale_y) * inverse).to_f32()?,
            skew_x: (-wide(self.skew_x) * inverse).to_f32()?,
            translate_x: cross(
                self.skew_x,
                self.translate_y,
                self.scale_y,
                self.translate_x,
            )
            .to_f32()?,
            skew_y: (-wide(self.skew_y) * inverse).to_f32()?,
            scale_y: (wide(self.scale_x) * inverse).to_f32()?,
            translate_y: cross(
                self.skew_y,
                self.translate_x,
                self.scale_x,
                self.translate_y,
            )
            .to_f32()?,
        };
        let is_finite = [
            inverted.scale_x,
            inverted.skew_x,
            inverted.translate_x,
            inverted.skew_y,
            inverted.scale_y,
            inverted.translate_y,
        ]
        .iter()
        .all(|value| value.is_finite());
        is_finite.then_some(inverted)
    }

    /// `setConcat(first, second)`: `second` applied first.
    fn concat(first: Self, second: Self) -> Self {
        let (first_kind, second_kind) = (first.kind(), second.kind());
        if first_kind == Kind::Identity {
            return second;
        }
        if second_kind == Kind::Identity {
            return first;
        }
        if first_kind != Kind::Affine && second_kind != Kind::Affine {
            return Self {
                scale_x: first.scale_x * second.scale_x,
                skew_x: 0.0,
                translate_x: first.scale_x * second.translate_x + first.translate_x,
                skew_y: 0.0,
                scale_y: first.scale_y * second.scale_y,
                translate_y: first.scale_y * second.translate_y + first.translate_y,
            };
        }
        let product = |first_factor: f32, second_factor: f32, third: f32, fourth: f32| {
            (f64::from(first_factor) * f64::from(second_factor)
                + f64::from(third) * f64::from(fourth))
            .to_f32()
            .unwrap_or(f32::NAN)
        };
        Self {
            scale_x: product(first.scale_x, second.scale_x, first.skew_x, second.skew_y),
            skew_x: product(first.scale_x, second.skew_x, first.skew_x, second.scale_y),
            translate_x: product(
                first.scale_x,
                second.translate_x,
                first.skew_x,
                second.translate_y,
            ) + first.translate_x,
            skew_y: product(first.skew_y, second.scale_x, first.scale_y, second.skew_y),
            scale_y: product(first.skew_y, second.skew_x, first.scale_y, second.scale_y),
            translate_y: product(
                first.skew_y,
                second.translate_x,
                first.scale_y,
                second.translate_y,
            ) + first.translate_y,
        }
    }

    /// The pipeline's matrix stage on a pixel center: `matrix_translate`,
    /// `matrix_scale_translate` or `matrix_2x3`.
    fn stage(&self, (horizontal, vertical): (f32, f32)) -> (f32, f32) {
        match self.kind() {
            Kind::Identity => (horizontal, vertical),
            Kind::Translate => (horizontal + self.translate_x, vertical + self.translate_y),
            Kind::ScaleTranslate => (
                self.translate_x + horizontal * self.scale_x,
                self.translate_y + vertical * self.scale_y,
            ),
            Kind::Affine => (
                (self.translate_x + vertical * self.skew_x) + horizontal * self.scale_x,
                (self.translate_y + vertical * self.scale_y) + horizontal * self.skew_y,
            ),
        }
    }
}

/// `SK_ScalarNearlyZero`.
const NEARLY_ZERO: f32 = 1.0 / 4096.0;

/// `createLinearGradient(x0, y0, x1, y1)` with two opaque stops at 0 and
/// 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LinearGradient {
    /// `(x0, y0)`.
    pub(crate) start: (f32, f32),
    /// `(x1, y1)`.
    pub(crate) end: (f32, f32),
    /// The colors at 0 and 1, red, green and blue.
    pub(crate) colors: [[u8; 3]; 2],
}

/// `createLinearGradient(x0, y0, x1, y1)` with two translucent stops at
/// 0 and 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AlphaLinearGradient {
    /// `(x0, y0)`.
    pub(crate) start: (f32, f32),
    /// `(x1, y1)`.
    pub(crate) end: (f32, f32),
    /// The colors at 0 and 1, red, green, blue and alpha.
    pub(crate) colors: [[u8; 4]; 2],
}

/// What fills or strokes a path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Paint {
    /// Opaque black (`#000000`).
    Black,
    /// Another opaque color, red, green and blue.
    Solid([u8; 3]),
    /// A color neither opaque nor transparent, red, green, blue and alpha
    /// (not premultiplied).
    Translucent([u8; 4]),
    /// A linear gradient of opaque stops.
    Linear(LinearGradient),
    /// A linear gradient of translucent stops.
    AlphaLinear(AlphaLinearGradient),
}

/// `pts_to_unit_matrix`: the gradient's line to the unit line on x.
fn points_to_unit((start, end): ((f32, f32), (f32, f32))) -> Affine {
    let vector = (end.0 - start.0, end.1 - start.1);
    let magnitude = (vector.0 * vector.0 + vector.1 * vector.1).sqrt();
    let inverse = if magnitude == 0.0 {
        0.0
    } else {
        1.0 / magnitude
    };
    let unit = (vector.0 * inverse, vector.1 * inverse);
    let (sine, cosine) = (-unit.1, unit.0);
    let one_minus_cosine = 1.0 - cosine;
    let turned = Affine {
        scale_x: cosine,
        skew_x: -sine,
        translate_x: sine * start.1 + one_minus_cosine * start.0,
        skew_y: sine,
        scale_y: cosine,
        translate_y: -sine * start.0 + one_minus_cosine * start.1,
    };
    let moved = Affine {
        translate_x: turned.translate_x + -start.0,
        translate_y: turned.translate_y + -start.1,
        ..turned
    };
    let scale = Affine {
        scale_x: inverse,
        skew_x: 0.0,
        translate_x: 0.0,
        skew_y: 0.0,
        scale_y: inverse,
        translate_y: 0.0,
    };
    Affine::concat(scale, moved)
}

/// A gradient ready to shade pixels: its total matrix from the canvas's
/// pixels to the unit line, and each channel's factor and bias.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shader {
    /// The device's pixels to the gradient's unit line.
    total: Affine,
    /// `factor` of `EvenlySpaced2StopGradientCtx`.
    factor: [f32; 4],
    /// `bias` of `EvenlySpaced2StopGradientCtx`.
    bias: [f32; 4],
}

impl Shader {
    /// The shader of `gradient` under `device`, `None` where the
    /// transform has no inverse.
    fn new(gradient: &LinearGradient, device: Affine) -> Option<Self> {
        let inverse = device.invert()?;
        let total = Affine::concat(points_to_unit((gradient.start, gradient.end)), inverse);
        let unit = |value: u8| f32::from(value) / CHANNEL_TOP;
        let [left, right] = gradient.colors;
        let mut factor = [0.0; 4];
        let mut bias = [1.0; 4];
        for channel in 0..3 {
            let (Some(first), Some(second)) = (left.get(channel), right.get(channel)) else {
                continue;
            };
            if let (Some(slot), Some(base)) = (factor.get_mut(channel), bias.get_mut(channel)) {
                *slot = unit(*second) - unit(*first);
                *base = unit(*first);
            }
        }
        Some(Self {
            total,
            factor,
            bias,
        })
    }

    /// The shader of a translucent two-stop gradient under `device`,
    /// `None` where the transform has no inverse.
    fn new_alpha(gradient: &AlphaLinearGradient, device: Affine) -> Option<Self> {
        let inverse = device.invert()?;
        let total = Affine::concat(points_to_unit((gradient.start, gradient.end)), inverse);
        let premultiplied = |[red, green, blue, alpha]: [u8; 4]| {
            let alpha_unit = f32::from(alpha) / CHANNEL_TOP;
            [
                f32::from(red) / CHANNEL_TOP * alpha_unit,
                f32::from(green) / CHANNEL_TOP * alpha_unit,
                f32::from(blue) / CHANNEL_TOP * alpha_unit,
                alpha_unit,
            ]
        };
        let left = premultiplied(gradient.colors[0]);
        let right = premultiplied(gradient.colors[1]);
        let mut factor = [0.0; 4];
        let mut bias = [0.0; 4];
        for channel in 0..4 {
            if let (Some(slot), Some(base), Some(first), Some(second)) = (
                factor.get_mut(channel),
                bias.get_mut(channel),
                left.get(channel),
                right.get(channel),
            ) {
                *slot = *second - *first;
                *base = *first;
            }
        }
        Some(Self {
            total,
            factor,
            bias,
        })
    }

    /// The color of pixel `(column, row)` in 16-bit lanes:
    /// `seed_shader`, the matrix, `clamp_x_1` and
    /// `evenly_spaced_2_stop_gradient`.
    fn color(&self, column: i32, row: i32) -> Option<[u16; 4]> {
        let center = (column.to_f32()? + 0.5, row.to_f32()? + 0.5);
        let (place, _) = self.total.stage(center);
        let position = place.clamp(0.0, 1.0);
        let mut color = [0_u16; 4];
        for (channel, slot) in color.iter_mut().enumerate() {
            let value = self.bias.get(channel)? + position * self.factor.get(channel)?;
            let kept = if channel == 3 {
                value
            } else {
                value.clamp(0.0, 1.0)
            };
            *slot = (kept * CHANNEL_TOP + 0.5).trunc().to_u16()?;
        }
        Some(color)
    }
}

/// `div255` of the 16-bit pipeline: `(v + 255) / 256`.
const fn divide_quickly(value: u16) -> u16 {
    value.wrapping_add(255) >> 8
}

/// `div255_accurate`.
const fn divide_accurately(value: u16) -> u16 {
    let rounded = value.wrapping_add(128);
    (rounded + (rounded >> 8)) >> 8
}

/// `from_float`: a share as a 16-bit lane.
fn lane_of(share: f32) -> Option<u16> {
    (share * CHANNEL_TOP + 0.5).trunc().to_u16()
}

/// `SkMulDiv255Round`.
fn multiply_rounded(first: u8, second: u8) -> u8 {
    let product = u16::from(first) * u16::from(second) + 128;
    u8::try_from((product + (product >> 8)) >> 8).unwrap_or(FULL)
}

/// The legacy black blitter's blend of `coverage` onto `pixel`.
fn blend_black(pixel: PremultipliedColorU8, coverage: u8) -> Option<PremultipliedColorU8> {
    let keep = 256 - u16::from(coverage);
    let channel = |value: u8| u8::try_from((u16::from(value) * keep) >> 8).ok();
    PremultipliedColorU8::from_rgba(
        channel(pixel.red())?,
        channel(pixel.green())?,
        channel(pixel.blue())?,
        coverage.checked_add(channel(pixel.alpha())?)?,
    )
}

/// The pipeline's `scale_1_float` of `color` by a lane.
fn scale_lanes(color: [u16; 4], lane: u16) -> [u16; 4] {
    color.map(|value| divide_quickly(value * lane))
}

/// The pipeline's `srcover` of `source` onto `pixel`, stored.
fn source_over(source: [u16; 4], pixel: PremultipliedColorU8) -> Option<PremultipliedColorU8> {
    let [red, green, blue, alpha] = source;
    let keep = 255 - alpha;
    let channel = |value: u16, under: u8| {
        u8::try_from(value + divide_accurately(u16::from(under) * keep)).ok()
    };
    PremultipliedColorU8::from_rgba(
        channel(red, pixel.red())?,
        channel(green, pixel.green())?,
        channel(blue, pixel.blue())?,
        channel(alpha, pixel.alpha())?,
    )
}

/// Where a shape is drawn: the canvas, the transform, the opacity and
/// the blend mode.
#[derive(Debug)]
pub(crate) struct Target<'canvas> {
    /// The canvas.
    pub(crate) canvas: &'canvas mut Pixmap,
    /// The current transform.
    pub(crate) matrix: Matrix,
    /// `globalAlpha`.
    pub(crate) alpha: f64,
    /// `globalCompositeOperation`.
    pub(crate) blending: crate::desktop::game::display::Blending,
}

/// The pixel at `(column, row)` of `canvas`, `None` outside.
fn pixel_index(canvas: &Pixmap, column: i32, row: i32) -> Option<usize> {
    let (width, height) = (
        i32::try_from(canvas.width()).ok()?,
        i32::try_from(canvas.height()).ok()?,
    );
    if column < 0 || row < 0 || column >= width || row >= height {
        return None;
    }
    usize::try_from(row * width + column).ok()
}

/// The canvas's bounds as a clip.
fn canvas_bounds(canvas: &Pixmap) -> Option<(i32, i32, i32, i32)> {
    Some((
        0,
        0,
        i32::try_from(canvas.width()).ok()?,
        i32::try_from(canvas.height()).ok()?,
    ))
}

/// `(left, top, right, bottom)` where `corners`, closed, are an upright
/// rectangle (`isRect`).
#[expect(clippy::float_cmp, reason = "Skia compares exactly")]
fn upright(corners: &[(f32, f32)]) -> Option<(f32, f32, f32, f32)> {
    let [first, second, third, fourth] = corners else {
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

/// The points `points` of user space in the canvas's pixels.
fn device_points(matrix: Matrix, points: &[(f32, f32)]) -> Option<Vec<(f32, f32)>> {
    let affine = Affine::of(matrix)?;
    Some(points.iter().map(|point| affine.map(*point)).collect())
}

/// An antialiased clip (`SkAAClip`): the coverage of a polygon over its
/// bounds in the canvas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClipMask {
    /// The coverage.
    alphas: Alphas,
    /// Its bounds, `(left, top, right, bottom)`.
    bounds: (i32, i32, i32, i32),
}

/// `clip()` of the closed convex polygon `points` under `matrix` on
/// `canvas`: the mask `SkAAClip::setPath` builds, `None` where it is
/// empty.
pub(crate) fn clip_polygon(
    canvas: &Pixmap,
    matrix: Matrix,
    points: &[(f32, f32)],
) -> Option<ClipMask> {
    let corners = device_points(matrix, points)?;
    let (left, top, right, bottom) = corners.iter().fold(
        (
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ),
        |(left, top, right, bottom), (horizontal, vertical)| {
            (
                left.min(*horizontal),
                top.min(*vertical),
                right.max(*horizontal),
                bottom.max(*vertical),
            )
        },
    );
    let whole = canvas_bounds(canvas)?;
    let bounds = (
        left.floor().to_i32()?.max(whole.0),
        top.floor().to_i32()?.max(whole.1),
        right.ceil().to_i32()?.min(whole.2),
        bottom.ceil().to_i32()?.min(whole.3),
    );
    if bounds.0 >= bounds.2 || bounds.1 >= bounds.3 {
        return None;
    }
    let alphas = polygon_coverage(&corners, bounds, upright(&corners), Blitting::Chosen)?;
    Some(ClipMask { alphas, bounds })
}

/// `fill()` of the closed convex polygon `points` with `paint` on
/// `target`, under `clip` where one is set.
pub(crate) fn fill_polygon(
    target: &mut Target<'_>,
    points: &[(f32, f32)],
    clip: Option<&ClipMask>,
    paint: &Paint,
) -> Option<()> {
    let corners = device_points(target.matrix, points)?;
    let (bounds, blitting) = match clip {
        Some(mask) => (mask.bounds, Blitting::Runs),
        None => (canvas_bounds(target.canvas)?, Blitting::Chosen),
    };
    let alphas = polygon_coverage(&corners, bounds, upright(&corners), blitting)?;
    paint_alphas(target, &alphas, clip, paint)
}

/// `fill()` with `paint` on `target` of the path of the closed `points`
/// contours (`rect` after `rect`), which is not convex: the nonzero
/// winding rule over all of them.
pub(crate) fn fill_contours(
    target: &mut Target<'_>,
    contours: &[Vec<(f32, f32)>],
    paint: &Paint,
) -> Option<()> {
    let mut mapped = Vec::new();
    for contour in contours {
        mapped.push(device_points(target.matrix, contour)?);
    }
    let borrowed: Vec<&[(f32, f32)]> = mapped.iter().map(Vec::as_slice).collect();
    let bounds = canvas_bounds(target.canvas)?;
    let rectangle = match borrowed.as_slice() {
        [only] => upright(only),
        _ => None,
    };
    let alphas = path_coverage(
        &borrowed,
        (bounds, rectangle),
        Blitting::Chosen,
        Shape::Concave,
    )?;
    paint_alphas(target, &alphas, None, paint)
}

/// Quarter-circle conic weight (`sqrt(2) / 2`).
const QUARTER_CIRCLE_WEIGHT: f32 = core::f32::consts::FRAC_1_SQRT_2;

/// Subdivide a conic `(start, control, end)` with `weight` into
/// `2^depth` quadratic segments (`SkConic::chop` + `chopIntoQuadsPOW2`).
fn push_conic_quads(
    (start, control, end): ((f32, f32), (f32, f32), (f32, f32)),
    weight: f32,
    depth: u32,
    out: &mut Vec<CoverageSegment>,
) {
    if depth == 0 {
        out.push(CoverageSegment::Quadratic([start, control, end]));
        return;
    }
    let scale = 1.0 / (1.0 + weight);
    let left_control = (
        (start.0 + weight * control.0) * scale,
        (start.1 + weight * control.1) * scale,
    );
    let right_control = (
        (weight * control.0 + end.0) * scale,
        (weight * control.1 + end.1) * scale,
    );
    let middle = (
        (left_control.0 + right_control.0) * 0.5,
        (left_control.1 + right_control.1) * 0.5,
    );
    let half_weight = ((1.0 + weight) * 0.5).sqrt();
    push_conic_quads((start, left_control, middle), half_weight, depth - 1, out);
    push_conic_quads((middle, right_control, end), half_weight, depth - 1, out);
}

/// Subdivision depth (`pow2`) for a quarter-circle conic of radius
/// `corner` (`SkConic::computeQuadPOW2` at `tol = 0.25`, at least 1).
fn round_rect_quad_depth(corner: f32) -> u32 {
    const TOLERANCE: f32 = 0.25;
    const MAX_DEPTH: u32 = 5;
    let factor = (QUARTER_CIRCLE_WEIGHT - 1.0) / (4.0 * (1.0 + QUARTER_CIRCLE_WEIGHT));
    let mut error = (factor * corner).abs() * core::f32::consts::SQRT_2;
    let mut depth = 1_u32;
    error *= 0.25;
    while depth < MAX_DEPTH && error > TOLERANCE {
        error *= 0.25;
        depth += 1;
    }
    depth
}

/// `roundRect` then `fill()` with `paint` on `target`: four straight
/// sides and four quarter-circle corners decomposed into Skia's conic
/// quadratics (`SkConic::chopIntoQuadsPOW2`), with the radius clamped
/// to half the smaller side.
pub(crate) fn fill_round_rect(
    target: &mut Target<'_>,
    (left, top, width, height): (f32, f32, f32, f32),
    radius: f32,
    paint: &Paint,
) -> Option<()> {
    if width <= 0.0 || height <= 0.0 {
        return Some(());
    }
    let right = left + width;
    let bottom = top + height;
    let corner = radius.max(0.0).min(width * 0.5).min(height * 0.5);
    if corner == 0.0 {
        return fill_polygon(
            target,
            &[(left, top), (right, top), (right, bottom), (left, bottom)],
            None,
            paint,
        );
    }
    let affine = Affine::of(target.matrix)?;
    let map = |point: (f32, f32)| affine.map(point);
    let depth = round_rect_quad_depth(corner * affine.max_scale());
    let mut segments = Vec::with_capacity(20);
    if left + corner < right - corner {
        segments.push(CoverageSegment::Line([
            map((left + corner, top)),
            map((right - corner, top)),
        ]));
    }
    push_conic_quads(
        (
            map((right - corner, top)),
            map((right, top)),
            map((right, top + corner)),
        ),
        QUARTER_CIRCLE_WEIGHT,
        depth,
        &mut segments,
    );
    if top + corner < bottom - corner {
        segments.push(CoverageSegment::Line([
            map((right, top + corner)),
            map((right, bottom - corner)),
        ]));
    }
    push_conic_quads(
        (
            map((right, bottom - corner)),
            map((right, bottom)),
            map((right - corner, bottom)),
        ),
        QUARTER_CIRCLE_WEIGHT,
        depth,
        &mut segments,
    );
    if left + corner < right - corner {
        segments.push(CoverageSegment::Line([
            map((right - corner, bottom)),
            map((left + corner, bottom)),
        ]));
    }
    push_conic_quads(
        (
            map((left + corner, bottom)),
            map((left, bottom)),
            map((left, bottom - corner)),
        ),
        QUARTER_CIRCLE_WEIGHT,
        depth,
        &mut segments,
    );
    if top + corner < bottom - corner {
        segments.push(CoverageSegment::Line([
            map((left, bottom - corner)),
            map((left, top + corner)),
        ]));
    }
    push_conic_quads(
        (
            map((left, top + corner)),
            map((left, top)),
            map((left + corner, top)),
        ),
        QUARTER_CIRCLE_WEIGHT,
        depth,
        &mut segments,
    );
    let mut bounds = (
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    );
    let mut point_count = 0_usize;
    let mut grow = |point: (f32, f32)| {
        bounds.0 = bounds.0.min(point.0);
        bounds.1 = bounds.1.min(point.1);
        bounds.2 = bounds.2.max(point.0);
        bounds.3 = bounds.3.max(point.1);
        point_count += 1;
    };
    for segment in &segments {
        match segment {
            CoverageSegment::Line(points) => {
                for point in points {
                    grow(*point);
                }
            }
            CoverageSegment::Quadratic(points) => {
                for point in points {
                    grow(*point);
                }
            }
            CoverageSegment::Cubic(points) => {
                for point in points {
                    grow(*point);
                }
            }
        }
    }
    let clip = canvas_bounds(target.canvas)?;
    let alphas = segments_coverage(
        &segments,
        (point_count, bounds),
        (clip, None),
        Shape::Concave,
    )?;
    paint_alphas(target, &alphas, None, paint)
}

/// The coverage `alphas`, under `clip` where one is set, painted with
/// `paint` onto `target`.
fn paint_alphas(
    target: &mut Target<'_>,
    alphas: &Alphas,
    clip: Option<&ClipMask>,
    paint: &Paint,
) -> Option<()> {
    let shader = match paint {
        Paint::Black | Paint::Solid(_) | Paint::Translucent(_) => None,
        Paint::Linear(gradient) => Some(Shader::new(gradient, Affine::of(target.matrix)?)?),
        Paint::AlphaLinear(gradient) => {
            Some(Shader::new_alpha(gradient, Affine::of(target.matrix)?)?)
        }
    };
    let solid = match paint {
        Paint::Solid(color) => Some((*color, alphas.is_mask())),
        Paint::Black | Paint::Linear(_) | Paint::AlphaLinear(_) | Paint::Translucent(_) => None,
    };
    let translucent = match paint {
        Paint::Translucent(color) => Some(*color),
        Paint::Black | Paint::Solid(_) | Paint::Linear(_) | Paint::AlphaLinear(_) => None,
    };
    let composite = match (target.blending, paint) {
        (
            Blending::Overlay | Blending::Multiply | Blending::Additive,
            Paint::Solid([red, green, blue]),
        ) => Some([*red, *green, *blue, FULL]),
        (
            Blending::Overlay | Blending::Multiply | Blending::Additive,
            Paint::Translucent(color),
        ) => Some(*color),
        (Blending::Overlay | Blending::Multiply | Blending::Additive, Paint::Black) => {
            Some([0, 0, 0, FULL])
        }
        _ => None,
    };
    let opacity = target.alpha.to_f32()?;
    for row in alphas.top..alphas.top + alphas.height {
        for column in alphas.left..alphas.left + alphas.width {
            let mut coverage = alphas.at(column, row);
            if let Some(mask) = clip {
                coverage = multiply_rounded(coverage, mask.alphas.at(column, row));
            }
            if coverage == 0 {
                continue;
            }
            if let Some(source) = composite {
                blend_composite(target, (column, row), coverage, source)?;
                continue;
            }
            match (solid, translucent) {
                (Some((color, is_mask)), _) => {
                    blend_solid(target, (column, row), coverage, (color, is_mask))?;
                }
                (None, Some(color)) => {
                    blend_translucent(target, (column, row), coverage, (color, alphas.is_mask()))?;
                }
                (None, None) => {
                    blend(target, (column, row), coverage, (shader.as_ref(), opacity))?;
                }
            }
        }
    }
    Some(())
}

/// Skia's low-precision multiply and overlay blend stages for solid fills.
/// Apply edge coverage to the result rather than scaling the source.
/// Only the selected overlay term is evaluated: the other can overflow
/// a 16-bit lane, even when both inputs are opaque.
fn blend_composite(
    target: &mut Target<'_>,
    (column, row): (i32, i32),
    coverage: u8,
    [red, green, blue, alpha]: [u8; 4],
) -> Option<()> {
    const TOP: u16 = 255;
    const DOUBLE: u16 = 2;
    let index = pixel_index(target.canvas, column, row)?;
    let pixel = target.canvas.pixels_mut().get_mut(index)?;
    let source_alpha = u16::from(alpha);
    let destination_alpha = u16::from(pixel.alpha());
    let amount = u16::from(coverage);
    let mix = |under: u16, result: u16| {
        u8::try_from(divide_quickly(under * (TOP - amount) + result * amount)).ok()
    };
    let channel = |value: u8, under: u8| {
        let source = u16::from(multiply_rounded(value, alpha));
        let destination = u16::from(under);
        if target.blending == Blending::Additive {
            return mix(destination, (source + destination).min(TOP));
        }
        let product = match target.blending {
            Blending::Multiply => source * destination,
            _ if DOUBLE * destination <= destination_alpha => DOUBLE * source * destination,
            _ => {
                source_alpha * destination_alpha
                    - DOUBLE * (source_alpha - source) * (destination_alpha - destination)
            }
        };
        let blended = divide_quickly(
            source * (TOP - destination_alpha) + destination * (TOP - source_alpha) + product,
        );
        mix(destination, blended)
    };
    let opacity = if target.blending == Blending::Additive {
        (source_alpha + destination_alpha).min(TOP)
    } else {
        source_alpha + divide_quickly(destination_alpha * (TOP - source_alpha))
    };
    *pixel = PremultipliedColorU8::from_rgba(
        channel(red, pixel.red())?,
        channel(green, pixel.green())?,
        channel(blue, pixel.blue())?,
        mix(destination_alpha, opacity)?,
    )?;
    Some(())
}

/// One pixel of `coverage` blended onto the target by the black blitter,
/// or the gradient's pipeline at `opacity`.
fn blend(
    target: &mut Target<'_>,
    (column, row): (i32, i32),
    coverage: u8,
    (shader, opacity): (Option<&Shader>, f32),
) -> Option<()> {
    let Some(index) = pixel_index(target.canvas, column, row) else {
        return Some(());
    };
    let pixel = *target.canvas.pixels().get(index)?;
    let blended = match shader {
        None => blend_black(pixel, coverage)?,
        Some(gradient) => {
            let mut color = gradient.color(column, row)?;
            if opacity < 1.0 {
                color = scale_lanes(color, lane_of(opacity)?);
            }
            if coverage != FULL {
                color = scale_lanes(color, lane_of(f32::from(coverage) / CHANNEL_TOP)?);
            }
            source_over(color, pixel)?
        }
    };
    *target.canvas.pixels_mut().get_mut(index)? = blended;
    Some(())
}

/// One pixel of `coverage` in the opaque `color`, by the legacy opaque
/// blitter: drawn as a mask (`blit_mask_d32_a8_opaque`: each channel
/// `(s*aa + s)/256 + (d*(255-aa) + d)/256`) where the mask blitter made
/// the coverage; else as a run (`blitAntiH`: the color times
/// `coverage + 1` over 256, laid over the pixel times `256 - its alpha`
/// over 256), written whole at full coverage.
///
/// # Incomplete
/// A full row's pair of pixels the run blitter's real blitter takes
/// (`blitAntiH2`, `SkFastFourByteInterp`) is blended as a run.
fn blend_solid(
    target: &mut Target<'_>,
    (column, row): (i32, i32),
    coverage: u8,
    (color, is_mask): ([u8; 3], bool),
) -> Option<()> {
    let Some(index) = pixel_index(target.canvas, column, row) else {
        return Some(());
    };
    let pixel = *target.canvas.pixels().get(index)?;
    let [red, green, blue] = color;
    let source = [red, green, blue, FULL];
    let under = [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()];
    let scale = |value: u8, by: u16| (u16::from(value) * by + u16::from(value)) >> 8;
    let mut blended = [0_u8; 4];
    let alpha = u16::from(coverage);
    if target.blending == crate::desktop::game::display::Blending::Additive {
        let scaled =
            source.map(|value| u8::try_from((u16::from(value) * (alpha + 1)) >> 8).unwrap_or(FULL));
        for (slot, (top, bottom)) in blended.iter_mut().zip(scaled.iter().zip(under)) {
            *slot = bottom.saturating_add(*top);
        }
    } else if is_mask {
        for (slot, (top, bottom)) in blended.iter_mut().zip(source.iter().zip(under)) {
            *slot = u8::try_from(scale(*top, alpha) + scale(bottom, 255 - alpha)).ok()?;
        }
    } else if coverage == FULL {
        blended = source;
    } else {
        let scaled = source.map(|value| (u16::from(value) * (alpha + 1)) >> 8);
        let keep = 256 - scaled.get(3).copied()?;
        for (slot, (top, bottom)) in blended.iter_mut().zip(scaled.iter().zip(under)) {
            *slot = u8::try_from(top + ((u16::from(bottom) * keep) >> 8)).ok()?;
        }
    }
    let [red, green, blue, alpha] = blended;
    *target.canvas.pixels_mut().get_mut(index)? =
        PremultipliedColorU8::from_rgba(red, green, blue, alpha)?;
    Some(())
}

/// `blit_row_color32`, `SkBlitRow::Color32` of one pixel: nothing for a
/// transparent `color` (premultiplied), the color itself for an opaque
/// one, else each channel of the pixel times `256 - alpha` over 256, plus
/// the color's.
pub(crate) fn color32(pixel: [u8; 4], color: [u8; 4]) -> [u8; 4] {
    let alpha = color[3];
    if alpha == 0 {
        return pixel;
    }
    if alpha == FULL {
        return color;
    }
    let keep = 256 - u16::from(alpha);
    let mut blended = [0_u8; 4];
    for (slot, (under, top)) in blended.iter_mut().zip(pixel.iter().zip(color)) {
        let scaled = (u16::from(*under) * keep) >> 8;
        *slot = u8::try_from(scaled + u16::from(top)).unwrap_or(FULL);
    }
    blended
}

/// One pixel of `coverage` in `color` (not premultiplied, neither opaque
/// nor transparent), by the legacy blitter of such a color
/// (`SkARGB32_Blitter`, its color premultiplied by `SkMulDiv255Round`):
/// drawn as a mask (`blit_mask_d32_a8_general`: the color times the
/// coverage, plus the pixel times 255 less that alpha, each product
/// `(a·b + a) >> 8`) where the mask blitter made the coverage; else as a
/// run (`blitAntiH`: the color times `coverage + 1` over 256
/// (`SkAlphaMulQ`), laid over the pixel by `SkBlitRow::Color32`).
fn blend_translucent(
    target: &mut Target<'_>,
    (column, row): (i32, i32),
    coverage: u8,
    (color, is_mask): ([u8; 4], bool),
) -> Option<()> {
    let Some(index) = pixel_index(target.canvas, column, row) else {
        return Some(());
    };
    let pixel = *target.canvas.pixels().get(index)?;
    let under = [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()];
    let [red, green, blue, alpha] = color;
    let blended = match (target.blending, is_mask) {
        (crate::desktop::game::display::Blending::Additive, _) => {
            let premultiplied = [
                multiply_rounded(red, alpha),
                multiply_rounded(green, alpha),
                multiply_rounded(blue, alpha),
                alpha,
            ];
            let scale = u16::from(coverage) + 1;
            let scaled = premultiplied
                .map(|value| u8::try_from((u16::from(value) * scale) >> 8).unwrap_or(FULL));
            [
                under[0].saturating_add(scaled[0]),
                under[1].saturating_add(scaled[1]),
                under[2].saturating_add(scaled[2]),
                under[3].saturating_add(scaled[3]),
            ]
        }
        (_, true) => crate::desktop::game::display::text::blend_mask_pixel(color, coverage, under),
        (_, false) => {
            let premultiplied = [
                multiply_rounded(red, alpha),
                multiply_rounded(green, alpha),
                multiply_rounded(blue, alpha),
                alpha,
            ];
            let scale = u16::from(coverage) + 1;
            let scaled = premultiplied
                .map(|value| u8::try_from((u16::from(value) * scale) >> 8).unwrap_or(FULL));
            color32(under, scaled)
        }
    };
    let [red, green, blue, alpha] = blended;
    *target.canvas.pixels_mut().get_mut(index)? =
        PremultipliedColorU8::from_rgba(red, green, blue, alpha)?;
    Some(())
}

/// The paint of a canvas color `color` (red, green, blue and alpha, not
/// premultiplied) under `globalAlpha` `opacity`: its alpha times the
/// opacity (`CanvasStyle::ApplyColorToFlags`), in 8 bits as the legacy
/// blitter takes the paint's color (`SkColor4f::toSkColor`, rounded half
/// up); `None` where it is transparent.
pub(crate) fn color_paint(color: [u8; 4], opacity: f64) -> Option<Paint> {
    let [red, green, blue, alpha] = color;
    let share = (f32::from(alpha) / CHANNEL_TOP) * opacity.to_f32()?;
    let scaled = (share * CHANNEL_TOP + 0.5)
        .trunc()
        .clamp(0.0, CHANNEL_TOP)
        .to_u8()?;
    match scaled {
        0 => None,
        FULL if [red, green, blue] == [0, 0, 0] => Some(Paint::Black),
        FULL => Some(Paint::Solid([red, green, blue])),
        _ => Some(Paint::Translucent([red, green, blue, scaled])),
    }
}

/// `stroke()` of the rectangle `(left, top, right, bottom)` (a path of
/// `rect` after `beginPath`, clockwise) `width` units wide with the miter
/// joins, as Skia strokes a rectangle (`SkStroke::strokeRect`): the
/// rectangle moved out by half the width, clockwise, and where the width
/// is below its width and height, the rectangle moved in by half the
/// width, counterclockwise, filled by the nonzero winding rule.
pub(crate) fn stroke_rectangle(
    target: &mut Target<'_>,
    (left, top, right, bottom): (f32, f32, f32, f32),
    width: f32,
    paint: &Paint,
) -> Option<()> {
    let radius = width / 2.0;
    if radius <= 0.0 {
        return Some(());
    }
    let (left, right) = (left.min(right), left.max(right));
    let (top, bottom) = (top.min(bottom), top.max(bottom));
    let mut contours = vec![vec![
        (left - radius, top - radius),
        (right + radius, top - radius),
        (right + radius, bottom + radius),
        (left - radius, bottom + radius),
    ]];
    if width < (right - left).min(bottom - top) {
        contours.push(vec![
            (left + radius, top + radius),
            (left + radius, bottom - radius),
            (right - radius, bottom - radius),
            (right - radius, top + radius),
        ]);
    }
    fill_contours(target, &contours, paint)
}

/// `stroke()` of the closed polygon `points` in black as a hairline (a
/// line one pixel wide that the transform does not widen): each segment,
/// the closing one last.
pub(crate) fn stroke_hairline(target: &mut Target<'_>, points: &[(f32, f32)]) -> Option<()> {
    let corners = device_points(target.matrix, points)?;
    let count = corners.len();
    for index in 0..count {
        let (Some(start), Some(end)) = (corners.get(index), corners.get((index + 1) % count))
        else {
            continue;
        };
        for (column, row, alpha) in hairline::hairline(*start, *end)? {
            let Some(at) = pixel_index(target.canvas, column, row) else {
                continue;
            };
            let pixel = *target.canvas.pixels().get(at)?;
            *target.canvas.pixels_mut().get_mut(at)? = blend_black(pixel, alpha)?;
        }
    }
    Some(())
}

/// One open line segment in single precision, `(start, end)`.
pub(crate) type Segment = ((f32, f32), (f32, f32));

/// `stroke()` of open line segments `segments` of `width` units in
/// `color` (red, green, blue and alpha, not premultiplied), butt caps,
/// as Skia strokes them (`SkDraw::drawPath`): a hairline with its
/// opacity scaled by `width * maxScale` where that is below 1 pixel
/// (`SkDrawTreatAAStrokeAsHairline`), else each segment expanded in user
/// space by half its width and filled.
pub(crate) fn stroke_segments(
    target: &mut Target<'_>,
    segments: &[Segment],
    width: f32,
    color: [u8; 4],
) -> Option<()> {
    if width <= 0.0 || segments.is_empty() {
        return Some(());
    }
    let affine = Affine::of(target.matrix)?;
    let device_width = width * affine.max_scale();
    if device_width < 1.0 {
        let Some(paint) = color_paint(color, target.alpha * f64::from(device_width)) else {
            return Some(());
        };
        for (start, end) in segments {
            let (mapped_start, mapped_end) = (affine.map(*start), affine.map(*end));
            for (column, row, alpha) in hairline::hairline(mapped_start, mapped_end)? {
                if alpha == 0 {
                    continue;
                }
                match paint {
                    Paint::Black => {
                        let _ = blend(target, (column, row), alpha, (None, 1.0));
                    }
                    Paint::Solid(rgb) => {
                        let _ = blend_solid(target, (column, row), alpha, (rgb, false));
                    }
                    Paint::Translucent(rgba) => {
                        let _ = blend_translucent(target, (column, row), alpha, (rgba, false));
                    }
                    Paint::Linear(_) | Paint::AlphaLinear(_) => {}
                }
            }
        }
        return Some(());
    }
    let Some(paint) = color_paint(color, target.alpha) else {
        return Some(());
    };
    let radius = width * 0.5;
    let mut contours = Vec::with_capacity(segments.len());
    for (start, end) in segments {
        let (delta_x, delta_y) = (end.0 - start.0, end.1 - start.1);
        let length = (delta_x * delta_x + delta_y * delta_y).sqrt();
        if length <= 0.0 {
            continue;
        }
        let normal = (-delta_y / length * radius, delta_x / length * radius);
        contours.push(vec![
            (start.0 + normal.0, start.1 + normal.1),
            (end.0 + normal.0, end.1 + normal.1),
            (end.0 - normal.0, end.1 - normal.1),
            (start.0 - normal.0, start.1 - normal.1),
        ]);
    }
    if contours.is_empty() {
        return Some(());
    }
    fill_contours(target, &contours, &paint)
}

#[cfg(test)]
mod tests;
