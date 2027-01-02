//! The page's display list, drawn as its canvas draws it: each clip saves
//! the context, moves it by its position (rounded where the clip asks),
//! turns it by its rotation, scales it, sets the blend mode and, below 1,
//! the opacity; draws its graphics, then its children in order, and
//! restores the context. A hidden clip, or one with an opacity of 0 or
//! less, draws nothing, its children neither.
//!
//! The context's state is the one of a 2D canvas: a transform kept in
//! double precision, an opacity and a blend mode that a clip replaces
//! rather than multiplies, and a save stack.
//!
//! # Quirk
//! A clip's opacity below 1 replaces the opacity its parent set: a child
//! at 0.5 of a parent at 0.2 draws at 0.5, and a child at 1 draws at the
//! parent's 0.2 (`opacity_replaces_the_parents`).
pub(crate) mod backgrounds;
pub(crate) mod characters;
pub(crate) mod color;
pub(crate) mod decors;
pub(crate) mod filter_cache;
pub(crate) mod hud;
pub(crate) mod lights;
pub(crate) mod mp_panels;
pub(crate) mod paths;
pub(crate) mod precache;
pub(crate) mod sampling;
pub(crate) mod screens;
pub(crate) mod sheet;
pub(crate) mod sheets;
pub(crate) mod sky;
pub(crate) mod stage;
pub(crate) mod text;
pub(crate) mod ui_widgets;
pub(crate) mod walls;

use crate::desktop::game::display::color::{ColorTransform, resolve_matrix};
use crate::desktop::game::display::filter_cache::{FilterCache, Source};
use crate::desktop::game::display::sampling::{
    Coverage, Mixing, TileMode, draw_filtered, draw_tiled,
};
use num_traits::ToPrimitive;
use pb2_game::level_variables::ScriptArray;
use pb2_game::trigger::filters::ColorFilter;
use std::ops::ControlFlow;
use tiny_skia::{
    BlendMode, FillRule, FilterQuality, Paint, PathBuilder, Pattern, Pixmap, Shader, SpreadMode,
    Transform,
};

/// Degrees in half a turn.
const HALF_TURN: f64 = 180.0;

/// How a clip's pixels mix with those under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Blending {
    /// Source over.
    #[default]
    Normal,
    /// `lighter`.
    Additive,
    /// `multiply`.
    Multiply,
    /// `overlay`.
    Overlay,
    /// `screen`.
    Screen,
}

impl Blending {
    /// The canvas's composite operation for the mode.
    pub(crate) const fn blend_mode(self) -> BlendMode {
        match self {
            Self::Normal => BlendMode::SourceOver,
            Self::Additive => BlendMode::Plus,
            Self::Multiply => BlendMode::Multiply,
            Self::Overlay => BlendMode::Overlay,
            Self::Screen => BlendMode::Screen,
        }
    }
}

/// A 2D affine transform in double precision, as a canvas keeps it:
/// `(a, b, c, d, e, f)` maps `(x, y)` to `(a*x+c*y+e, b*x+d*y+f)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Matrix {
    /// `a`.
    pub(crate) scale_x: f64,
    /// `b`.
    pub(crate) skew_y: f64,
    /// `c`.
    pub(crate) skew_x: f64,
    /// `d`.
    pub(crate) scale_y: f64,
    /// `e`.
    pub(crate) translate_x: f64,
    /// `f`.
    pub(crate) translate_y: f64,
}

impl Matrix {
    /// The identity.
    pub(crate) const IDENTITY: Self = Self {
        scale_x: 1.0,
        skew_y: 0.0,
        skew_x: 0.0,
        scale_y: 1.0,
        translate_x: 0.0,
        translate_y: 0.0,
    };

    /// `self` then `other` applied first: the canvas's `transform(...)`.
    pub(crate) fn multiply(self, other: Self) -> Self {
        Self {
            scale_x: self.scale_x * other.scale_x + self.skew_x * other.skew_y,
            skew_y: self.skew_y * other.scale_x + self.scale_y * other.skew_y,
            skew_x: self.scale_x * other.skew_x + self.skew_x * other.scale_y,
            scale_y: self.skew_y * other.skew_x + self.scale_y * other.scale_y,
            translate_x: self.scale_x * other.translate_x
                + self.skew_x * other.translate_y
                + self.translate_x,
            translate_y: self.skew_y * other.translate_x
                + self.scale_y * other.translate_y
                + self.translate_y,
        }
    }

    /// `translate(x, y)`.
    pub(crate) fn translate(self, horizontal: f64, vertical: f64) -> Self {
        self.multiply(Self {
            translate_x: horizontal,
            translate_y: vertical,
            ..Self::IDENTITY
        })
    }

    /// The canvas records a rotation in single-precision degrees. The
    /// raster matrix converts them back to radians and snaps sine and
    /// cosine near zero before selecting the image sampling path.
    pub(crate) fn rotate(self, angle: f64) -> Self {
        const SIN_COS_NEARLY_ZERO: f32 = 1.0 / 65_536.0;
        const RADIANS_PER_DEGREE: f32 = core::f32::consts::PI / 180.0;
        fn snap(value: f32) -> f64 {
            if value.abs() <= SIN_COS_NEARLY_ZERO {
                0.0
            } else {
                f64::from(value)
            }
        }
        let degrees = angle
            .to_degrees()
            .clamp(f64::from(f32::MIN), f64::from(f32::MAX));
        let radians = degrees.to_f32().unwrap_or_default() * RADIANS_PER_DEGREE;
        let sine = snap(radians.sin());
        let cosine = snap(radians.cos());
        self.multiply(Self {
            scale_x: cosine,
            skew_y: sine,
            skew_x: -sine,
            scale_y: cosine,
            ..Self::IDENTITY
        })
    }

    /// `scale(x, y)`.
    pub(crate) fn scale(self, horizontal: f64, vertical: f64) -> Self {
        self.multiply(Self {
            scale_x: horizontal,
            scale_y: vertical,
            ..Self::IDENTITY
        })
    }

    /// The transform in the single precision the rasterizer draws with.
    pub(crate) fn to_transform(self) -> Option<Transform> {
        Some(Transform::from_row(
            self.scale_x.to_f32()?,
            self.skew_y.to_f32()?,
            self.skew_x.to_f32()?,
            self.scale_y.to_f32()?,
            self.translate_x.to_f32()?,
            self.translate_y.to_f32()?,
        ))
    }
}

/// The state a canvas saves and restores.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Context {
    /// The current transform.
    pub(crate) matrix: Matrix,
    /// `globalAlpha`.
    pub(crate) alpha: f64,
    /// `globalCompositeOperation`.
    pub(crate) blending: Blending,
}

impl Default for Context {
    fn default() -> Self {
        Self {
            matrix: Matrix::IDENTITY,
            alpha: 1.0,
            blending: Blending::Normal,
        }
    }
}

/// `drawImage(image, sx, sy, sw, sh, dx, dy, dw, dh)`: the part of
/// texture `texture` at the source rectangle, drawn into the destination
/// rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DrawImage {
    /// The texture, by its place in the stage's textures.
    pub(crate) texture: usize,
    /// `sx`, `sy`, `sw`, `sh`.
    pub(crate) source: (f64, f64, f64, f64),
    /// `dx`, `dy`, `dw`, `dh`.
    pub(crate) destination: (f64, f64, f64, f64),
}

/// `beginFill(color)`, `drawRect(x, y, width, height)` and `endFill()`:
/// a rectangle filled with one color, its edges smoothed as a canvas's
/// `fill` smooths them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RectangleFill {
    /// `x`, `y`, `width`, `height`.
    pub(crate) rectangle: (f64, f64, f64, f64),
    /// The fill color, red, green, blue and alpha.
    pub(crate) color: [u8; 4],
}

/// `beginBitmapFill(image, matrix, true, true)`, `moveTo` and `lineTo`
/// through four corners and `endFill()` in a graphics that does not
/// precache: the context moves by the matrix's translation, the path
/// goes through the corners less it, and the image's pattern (`repeat`),
/// anchored at the moved origin, fills it, smoothed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BitmapFill {
    /// The image, by its place in the stage's textures.
    pub(crate) texture: usize,
    /// The matrix's `tx` and `ty`; `(0, 0)` without a matrix.
    pub(crate) translate: (f64, f64),
    /// The corners in drawing order.
    pub(crate) corners: [(f64, f64); 4],
}

/// One drawing of a clip's graphics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Operation {
    /// A part of a texture.
    Image(DrawImage),
    /// A filled rectangle.
    Fill(RectangleFill),
    /// A bitmap fill drawn as it is.
    Bitmap(BitmapFill),
    /// The fill of a character's health bar.
    Bar(BarFill),
    /// A rectangle filled and stroked as the page's shapes are.
    Shape(ShapeRectangle),
    /// A convex polygon filled as the page's shapes are.
    Polygon(ShapePolygon),
    /// A rounded rectangle filled as the page's shapes are.
    RoundRect(ShapeRoundRect),
    /// A rectangle filled with a two-stop translucent linear gradient.
    Gradient(ShapeGradient),
    /// Open line segments stroked as the page's shapes are.
    Segments(StrokeSegments),
}

/// `beginFill(fill)`, a closed convex polygon and `endFill()` in a
/// graphics that does not precache.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ShapePolygon {
    /// Vertices in user coordinates.
    pub(crate) points: &'static [(f64, f64)],
    /// The fill color, red, green, blue and alpha.
    pub(crate) fill: [u8; 4],
}

/// `beginFill(fill)`, `drawRoundRect(x, y, width, height, radius)` and
/// `endFill()` in a graphics that does not precache.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ShapeRoundRect {
    /// `x`, `y`, `width`, `height`.
    pub(crate) rectangle: (f64, f64, f64, f64),
    /// Corner radius.
    pub(crate) radius: f64,
    /// The fill color, red, green, blue and alpha.
    pub(crate) fill: [u8; 4],
}

/// `createLinearGradient(x0, y0, x1, y1, [0, 1], colors)`,
/// `drawRect(x, y, width, height)` and `endFill()` in a graphics that
/// does not precache.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ShapeGradient {
    /// `x`, `y`, `width`, `height`.
    pub(crate) rectangle: (f64, f64, f64, f64),
    /// Gradient start `(x0, y0)`.
    pub(crate) start: (f64, f64),
    /// Gradient end `(x1, y1)`.
    pub(crate) end: (f64, f64),
    /// Colors at stops 0 and 1, red, green, blue and alpha.
    pub(crate) colors: [[u8; 4]; 2],
}

/// One open line segment in user coordinates, `(start, end)`.
pub(crate) type Segment = ((f64, f64), (f64, f64));

/// `setStokeStyle(width, color)`, `moveTo`/`lineTo` pairs and `stroke()`
/// in a graphics that does not precache.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct StrokeSegments {
    /// `lineWidth`.
    pub(crate) width: f64,
    /// The stroke color, red, green, blue and alpha.
    pub(crate) color: [u8; 4],
    /// Each segment `(start, end)`.
    pub(crate) segments: &'static [Segment],
}

/// `setStokeStyle(width, stroke)` where there is a stroke, then
/// `beginFill(fill)`, `drawRect(x, y, width, height)`, `endFill()` and
/// `stroke()` in a graphics that does not precache: the rectangle filled
/// ([`crate::desktop::game::display::paths::fill_polygon`]), then
/// stroked ([`crate::desktop::game::display::paths::stroke_rectangle`]),
/// each color under the context's opacity
/// ([`crate::desktop::game::display::paths::color_paint`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ShapeRectangle {
    /// `x`, `y`, `width`, `height`.
    pub(crate) rectangle: (f64, f64, f64, f64),
    /// The fill color, red, green, blue and alpha.
    pub(crate) fill: [u8; 4],
    /// The stroke's width and color, `None` without a stroke.
    pub(crate) stroke: Option<(f64, [u8; 4])>,
}

/// The fill of a character's or vehicle's health bar
/// ([`crate::desktop::game::display::paths::gui::draw_bar`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BarFill {
    /// Character or vehicle bar geometry.
    pub(crate) kind: crate::desktop::game::display::paths::gui::GuiKind,
    /// The share of the bar's width it keeps.
    pub(crate) share: f64,
    /// The colors of its last redraw, red, green and blue at 0 and 1.
    pub(crate) colors: [[u8; 3]; 2],
}

/// The prerender callback a far background gives its sprite, run before
/// the sprite's graphics: it clips the context to the background's
/// rectangle, moves it back by the `game` clip's place over the zoom,
/// scales it so that the image covers the 800 by 400 stage (over the
/// zoom) and fills the rectangle there with the image's pattern; the
/// clip stays for the rest of the sprite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FarFill {
    /// The image's place in the stage's textures, `None` where it is a
    /// library image or a canvas, whose `canvas` is `undefined`: reading
    /// its `width` throws, and the page's drawing stops there.
    pub(crate) texture: Option<usize>,
    /// The image's width and height.
    pub(crate) size: (f64, f64),
    /// `x`, `y`, `w`, `h`.
    pub(crate) rectangle: (f64, f64, f64, f64),
    /// `game.x` and `game.y` as the callback reads them.
    pub(crate) camera: (f64, f64),
    /// The zoom, `game_scale`.
    pub(crate) zoom: f64,
}

/// A clip of the display list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Clip {
    /// `x`.
    pub(crate) horizontal: f64,
    /// `y`.
    pub(crate) vertical: f64,
    /// `rotation`, in degrees.
    pub(crate) rotation: f64,
    /// `scaleX`.
    pub(crate) scale_x: f64,
    /// `scaleY`.
    pub(crate) scale_y: f64,
    /// `alpha`.
    pub(crate) alpha: f64,
    /// `_visible`.
    pub(crate) visible: bool,
    /// `round_position_on_render`.
    pub(crate) round_position: bool,
    /// `blending`.
    pub(crate) blending: Blending,
    /// The draw operations of its graphics, `None` for a clip without
    /// graphics.
    pub(crate) graphics: Option<Vec<Operation>>,
    /// `transform.colorTransform` where it was set, which its graphics'
    /// images are drawn through (not its children's).
    pub(crate) color_transform: Option<ColorTransform>,
    /// The first `ColorMatrixFilter` of its `filters`, which its
    /// graphics' images are drawn through after the color transform.
    pub(crate) color_filter: Option<ColorFilter>,
    /// `context2d_prerender_callback`, a far background's fill.
    pub(crate) prerender: Option<FarFill>,
    /// Axis-aligned mask rectangle `(x, y, width, height)` applied to this
    /// clip's graphics and children (`ctx.rect(...); ctx.clip()`).
    pub(crate) mask_rect: Option<(f64, f64, f64, f64)>,
    /// `onOcclusionTest`: the key its result is recorded under as
    /// `last_occlusion_result`, and the result the test gives at this
    /// drawing; a clip whose test fails draws nothing, its children
    /// neither.
    pub(crate) occlusion: Option<(usize, bool)>,
    /// The children, drawn in order.
    pub(crate) children: Vec<Clip>,
}

impl Default for Clip {
    fn default() -> Self {
        Self {
            horizontal: 0.0,
            vertical: 0.0,
            rotation: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            alpha: 1.0,
            visible: true,
            round_position: false,
            blending: Blending::Normal,
            graphics: None,
            color_transform: None,
            color_filter: None,
            prerender: None,
            mask_rect: None,
            occlusion: None,
            children: Vec::new(),
        }
    }
}

/// The bounds of a graphics' operations as its `drawImage` and
/// `drawRect` widen them from `(0, 0, 0, 0)`: a graphics whose bounds are
/// a point draws nothing.
pub(crate) fn bounds(operations: &[Operation]) -> (f64, f64, f64, f64) {
    operations.iter().fold(
        (0.0, 0.0, 0.0, 0.0),
        |(left, top, right, bottom), operation| {
            let corners = match operation {
                Operation::Image(image) => rectangle_corners(image.destination),
                Operation::Fill(fill) => rectangle_corners(fill.rectangle),
                Operation::Shape(shape) => rectangle_corners(shape.rectangle),
                Operation::RoundRect(round) => rectangle_corners(round.rectangle),
                Operation::Gradient(gradient) => rectangle_corners(gradient.rectangle),
                Operation::Polygon(polygon) => {
                    return polygon.points.iter().fold(
                        (left, top, right, bottom),
                        |(left, top, right, bottom), (horizontal, vertical)| {
                            (
                                left.min(*horizontal),
                                top.min(*vertical),
                                right.max(*horizontal),
                                bottom.max(*vertical),
                            )
                        },
                    );
                }
                Operation::Segments(lines) => {
                    return lines.segments.iter().fold(
                        (left, top, right, bottom),
                        |(left, top, right, bottom), (start, end)| {
                            (
                                left.min(start.0).min(end.0),
                                top.min(start.1).min(end.1),
                                right.max(start.0).max(end.0),
                                bottom.max(start.1).max(end.1),
                            )
                        },
                    );
                }
                Operation::Bitmap(fill) => fill.corners,
                Operation::Bar(fill) => rectangle_corners(
                    crate::desktop::game::display::paths::gui::bar_rectangle(fill.kind, fill.share),
                ),
            };
            corners.iter().fold(
                (left, top, right, bottom),
                |(left, top, right, bottom), (horizontal, vertical)| {
                    (
                        left.min(*horizontal),
                        top.min(*vertical),
                        right.max(*horizontal),
                        bottom.max(*vertical),
                    )
                },
            )
        },
    )
}

/// The corners of the rectangle `(x, y, width, height)`.
fn rectangle_corners((left, top, width, height): (f64, f64, f64, f64)) -> [(f64, f64); 4] {
    [
        (left, top),
        (left + width, top),
        (left + width, top + height),
        (left, top + height),
    ]
}

/// The context inside `clip`, as the clip sets it before it draws. A
/// canvas ignores a `translate`, `rotate` or `scale` of an argument that
/// is not finite.
#[expect(clippy::float_cmp, reason = "The canvas code compares exactly")]
pub(crate) fn enter(context: Context, clip: &Clip) -> Context {
    let mut inside = context;
    if clip.round_position {
        let (horizontal, vertical) = (round_half_up(clip.horizontal), round_half_up(clip.vertical));
        if horizontal.is_finite() && vertical.is_finite() {
            inside.matrix = inside.matrix.translate(horizontal, vertical);
        }
    } else if (clip.horizontal != 0.0 || clip.vertical != 0.0)
        && clip.horizontal.is_finite()
        && clip.vertical.is_finite()
    {
        inside.matrix = inside.matrix.translate(clip.horizontal, clip.vertical);
    }
    if clip.rotation != 0.0 {
        let angle = clip.rotation / HALF_TURN * core::f64::consts::PI;
        if angle.is_finite() {
            inside.matrix = inside.matrix.rotate(angle);
        }
    }
    if (clip.scale_x != 1.0 || clip.scale_y != 1.0)
        && clip.scale_x.is_finite()
        && clip.scale_y.is_finite()
    {
        inside.matrix = inside.matrix.scale(clip.scale_x, clip.scale_y);
    }
    if clip.blending != Blending::Normal {
        inside.blending = clip.blending;
    }
    if clip.alpha < 1.0 {
        inside.alpha = clip.alpha;
    }
    inside
}

/// `Math.round`: halves up.
fn round_half_up(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// Draw `clip` and its children onto `canvas` with `context`, taking the
/// textures from `textures`; one not loaded (`None`) draws nothing.
/// [`ControlFlow::Break`] where a far background's callback throws: the
/// page draws nothing more of the stage.
#[cfg(test)]
pub(crate) fn render_recursively(
    clip: &Clip,
    context: Context,
    canvas: &mut Pixmap,
    textures: &[Option<Pixmap>],
) -> ControlFlow<()> {
    let mut surface = Surface {
        canvas,
        textures,
        arrays: &[],
        cache: &mut FilterCache::default(),
        time: 0.0,
    };
    render_recording(clip, context, &mut surface, &mut Vec::new())
}

/// Where a drawing goes and what it reads: the canvas, the textures, the
/// level variables' arrays a filter reads, the cache of filtered images
/// and the drawing's `Date.now()`.
#[derive(Debug)]
pub(crate) struct Surface<'drawing> {
    /// The canvas.
    pub(crate) canvas: &'drawing mut Pixmap,
    /// The textures.
    pub(crate) textures: &'drawing [Option<Pixmap>],
    /// The level variables' arrays.
    pub(crate) arrays: &'drawing [ScriptArray],
    /// The filtered images.
    pub(crate) cache: &'drawing mut FilterCache,
    /// `Date.now()` of the drawing.
    pub(crate) time: f64,
}

/// [`render_recursively`] onto `surface`, recording in `occlusions` the
/// result of each occlusion test the drawing reaches, in order.
/// [`ControlFlow::Break`] also where a color matrix filter throws.
pub(crate) fn render_recording(
    clip: &Clip,
    context: Context,
    surface: &mut Surface<'_>,
    occlusions: &mut Vec<(usize, bool)>,
) -> ControlFlow<()> {
    if !clip.visible {
        return ControlFlow::Continue(());
    }
    if clip.alpha <= 0.0 {
        return ControlFlow::Continue(());
    }
    if let Some((key, is_on_screen)) = clip.occlusion {
        occlusions.push((key, is_on_screen));
        if !is_on_screen {
            return ControlFlow::Continue(());
        }
    }
    let inside = enter(context, clip);
    if let Some(rect) = clip.mask_rect {
        return render_clipped(clip, inside, rect, surface, occlusions);
    }
    render_body(clip, inside, surface, occlusions)
}

/// Render `clip`'s graphics and children inside an axis-aligned clip
/// rectangle `(x, y, width, height)` in `inside`'s user space.
fn render_clipped(
    clip: &Clip,
    inside: Context,
    (left, top, width, height): (f64, f64, f64, f64),
    surface: &mut Surface<'_>,
    occlusions: &mut Vec<(usize, bool)>,
) -> ControlFlow<()> {
    let corners =
        rectangle_corners((left, top, width, height)).map(|corner| apply(inside.matrix, corner));
    let (min_x, min_y, max_x, max_y) = corners.iter().fold(
        (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ),
        |(min_x, min_y, max_x, max_y), (horizontal, vertical)| {
            (
                min_x.min(*horizontal),
                min_y.min(*vertical),
                max_x.max(*horizontal),
                max_y.max(*vertical),
            )
        },
    );
    let canvas_width = usize::try_from(surface.canvas.width()).unwrap_or(0);
    let canvas_height = usize::try_from(surface.canvas.height()).unwrap_or(0);
    let start_x = min_x
        .floor()
        .max(0.0)
        .to_usize()
        .unwrap_or(0)
        .min(canvas_width);
    let start_y = min_y
        .floor()
        .max(0.0)
        .to_usize()
        .unwrap_or(0)
        .min(canvas_height);
    let end_x = max_x
        .ceil()
        .max(0.0)
        .to_usize()
        .unwrap_or(0)
        .min(canvas_width);
    let end_y = max_y
        .ceil()
        .max(0.0)
        .to_usize()
        .unwrap_or(0)
        .min(canvas_height);
    let mut scratch = surface.canvas.clone();
    let mut inner = Surface {
        canvas: &mut scratch,
        textures: surface.textures,
        arrays: surface.arrays,
        cache: surface.cache,
        time: surface.time,
    };
    let flow = render_body(clip, inside, &mut inner, occlusions);
    if start_x < end_x && start_y < end_y {
        let dest_pixels = surface.canvas.pixels_mut();
        let src_pixels = scratch.pixels();
        for row in start_y..end_y {
            let row_start = row * canvas_width;
            if let (Some(dest_row), Some(src_row)) = (
                dest_pixels.get_mut(row_start + start_x..row_start + end_x),
                src_pixels.get(row_start + start_x..row_start + end_x),
            ) {
                dest_row.copy_from_slice(src_row);
            }
        }
    }
    flow
}

/// Render `clip`'s prerender callback, graphics and children onto
/// `surface` with `inside`.
fn render_body(
    clip: &Clip,
    inside: Context,
    surface: &mut Surface<'_>,
    occlusions: &mut Vec<(usize, bool)>,
) -> ControlFlow<()> {
    if let Some(far) = &clip.prerender {
        far_fill(surface.canvas, inside, far, surface.textures)?;
    }
    if let Some(operations) = &clip.graphics {
        let (left, top, right, bottom) = bounds(operations);
        #[expect(clippy::float_cmp, reason = "The canvas code compares exactly")]
        let is_point = left == right && top == bottom;
        if !is_point {
            for operation in operations {
                match operation {
                    Operation::Image(image) => draw_image(
                        surface,
                        inside,
                        (
                            image,
                            clip.color_transform.as_ref(),
                            clip.color_filter.as_ref(),
                        ),
                    )?,
                    Operation::Fill(fill) => fill_rectangle(surface.canvas, inside, fill),
                    Operation::Shape(shape) => {
                        let _ = draw_shape(surface.canvas, inside, shape);
                    }
                    Operation::Polygon(polygon) => {
                        let _ = draw_polygon(surface.canvas, inside, polygon);
                    }
                    Operation::RoundRect(round) => {
                        let _ = draw_round_rect(surface.canvas, inside, round);
                    }
                    Operation::Gradient(gradient) => {
                        let _ = draw_gradient(surface.canvas, inside, gradient);
                    }
                    Operation::Segments(lines) => {
                        let _ = draw_segments(surface.canvas, inside, lines);
                    }
                    Operation::Bitmap(fill) => {
                        fill_bitmap(surface.canvas, inside, fill, surface.textures);
                    }
                    Operation::Bar(fill) => {
                        let _ = crate::desktop::game::display::paths::gui::draw_bar(
                            surface.canvas,
                            inside,
                            (fill.kind, fill.share, fill.colors),
                        );
                    }
                }
            }
        }
    }
    for child in &clip.children {
        render_recording(child, inside, surface, occlusions)?;
    }
    ControlFlow::Continue(())
}

/// The pattern paint of `texture` under `context`'s opacity and blend
/// mode, anchored at the user space's origin, smoothed.
fn pattern_paint(texture: &Pixmap, context: Context) -> Paint<'_> {
    let mut shader: Shader<'_> = Pattern::new(
        texture.as_ref(),
        SpreadMode::Repeat,
        FilterQuality::Bilinear,
        1.0,
        Transform::identity(),
    );
    if let Some(opacity) = context.alpha.to_f32() {
        shader.apply_opacity(opacity);
    }
    Paint {
        shader,
        anti_alias: true,
        blend_mode: context.blending.blend_mode(),
        ..Paint::default()
    }
}

/// The closed path through `corners`, each moved by `shift`.
fn polygon(corners: &[(f64, f64)], shift: (f64, f64)) -> Option<tiny_skia::Path> {
    let mut path = PathBuilder::new();
    for (index, (horizontal, vertical)) in corners.iter().enumerate() {
        let point = (
            (horizontal + shift.0).to_f32()?,
            (vertical + shift.1).to_f32()?,
        );
        if index == 0 {
            path.move_to(point.0, point.1);
        } else {
            path.line_to(point.0, point.1);
        }
    }
    path.close();
    path.finish()
}

/// A bitmap fill drawn as it is under `context`
/// ([`BitmapFill`]).
fn fill_bitmap(
    canvas: &mut Pixmap,
    context: Context,
    fill: &BitmapFill,
    textures: &[Option<Pixmap>],
) {
    let Some(Some(texture)) = textures.get(fill.texture) else {
        return;
    };
    let (offset_horizontal, offset_vertical) = fill.translate;
    let moved = context.matrix.translate(offset_horizontal, offset_vertical);
    let Some(transform) = moved.to_transform() else {
        return;
    };
    let Some(path) = polygon(&fill.corners, (-offset_horizontal, -offset_vertical)) else {
        return;
    };
    let paint = pattern_paint(texture, context);
    canvas.fill_path(&path, &paint, FillRule::Winding, transform, None);
}

/// A far background's callback under `context` ([`FarFill`]).
fn far_fill(
    canvas: &mut Pixmap,
    context: Context,
    far: &FarFill,
    textures: &[Option<Pixmap>],
) -> ControlFlow<()> {
    let Some(texture_index) = far.texture else {
        return ControlFlow::Break(());
    };
    let Some(Some(texture)) = textures.get(texture_index) else {
        return ControlFlow::Continue(());
    };
    let (camera_horizontal, camera_vertical) = far.camera;
    let mut matrix = context
        .matrix
        .translate(-camera_horizontal / far.zoom, -camera_vertical / far.zoom);
    let scale = (FAR_COVER.0 / far.size.0).max(FAR_COVER.1 / far.size.1) / far.zoom;
    #[expect(clippy::float_cmp, reason = "The callback compares exactly")]
    let is_scaled = scale != 1.0;
    if is_scaled {
        matrix = matrix.scale(scale, scale);
    }
    let Some(opacity) = context.alpha.to_f32() else {
        return ControlFlow::Continue(());
    };
    let corners = rectangle_corners(far.rectangle).map(|corner| apply(context.matrix, corner));
    let is_upright = context.matrix.skew_x == 0.0 && context.matrix.skew_y == 0.0;
    let rectangle = is_upright.then(|| {
        corners.iter().fold(
            (
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ),
            |(left, top, right, bottom), (horizontal, vertical)| {
                (
                    left.min(*horizontal),
                    top.min(*vertical),
                    right.max(*horizontal),
                    bottom.max(*vertical),
                )
            },
        )
    });
    let coverage = Coverage::Smoothed(corners, rectangle);
    let mixing = Mixing {
        opacity,
        blend_mode: context.blending.blend_mode(),
    };
    let _ = draw_tiled(
        canvas,
        texture,
        (matrix, coverage),
        TileMode::Repeat,
        mixing,
    );
    ControlFlow::Continue(())
}

/// The stage's size a far background's image covers.
const FAR_COVER: (f64, f64) = (800.0, 400.0);

/// `drawImage` with nine arguments under `context`, through the canvas's
/// bilinear filter ([`crate::desktop::game::display::sampling`]): the
/// destination rectangle is filled with the image mapped onto it, the
/// filter reading the image's pixels around the source rectangle too, as
/// the canvas's specification asks, and clamping at the image's edges.
/// The edges of the rectangle are smoothed only where the transform turns
/// or skews it or it covers less than a pixel, as the canvas decides;
/// otherwise each is rounded to a whole pixel. The image goes through the
/// clip's color transform where it has one.
fn draw_image(
    surface: &mut Surface<'_>,
    context: Context,
    (operation, color_transform, color_filter): (
        &DrawImage,
        Option<&ColorTransform>,
        Option<&ColorFilter>,
    ),
) -> ControlFlow<()> {
    let Some(Some(texture)) = surface.textures.get(operation.texture) else {
        return ControlFlow::Continue(());
    };
    let image = match filtered_image(
        surface,
        (operation.texture, texture),
        (color_transform, color_filter),
    ) {
        Filtered::Thrown => return ControlFlow::Break(()),
        Filtered::Cached(id) => surface.cache.image(id),
        Filtered::Texture => Some(texture),
    };
    let Some(image) = image else {
        return ControlFlow::Continue(());
    };
    let (source_left, source_top, source_width, source_height) = operation.source;
    let (left, top, width, height) = operation.destination;
    let Some((part, (part_left, part_top))) = source_part(image, operation.source) else {
        return ControlFlow::Continue(());
    };
    let placed = Matrix::IDENTITY
        .translate(left, top)
        .scale(width / source_width, height / source_height)
        .translate(part_left - source_left, part_top - source_top);
    let device = context.matrix.multiply(placed);
    let Some(opacity) = context.alpha.to_f32() else {
        return ControlFlow::Continue(());
    };
    let coverage = if is_smoothed(context.matrix, (width, height)) {
        let corners =
            rectangle_corners(operation.destination).map(|corner| apply(context.matrix, corner));
        let is_upright = context.matrix.skew_x == 0.0 && context.matrix.skew_y == 0.0;
        let rectangle = is_upright.then(|| {
            corners.iter().fold(
                (
                    f64::INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::NEG_INFINITY,
                ),
                |(left, top, right, bottom), (horizontal, vertical)| {
                    (
                        left.min(*horizontal),
                        top.min(*vertical),
                        right.max(*horizontal),
                        bottom.max(*vertical),
                    )
                },
            )
        });
        Coverage::Smoothed(corners, rectangle)
    } else {
        Coverage::Snapped(snapped_rectangle(context.matrix, operation.destination))
    };
    let mixing = Mixing {
        opacity,
        blend_mode: context.blending.blend_mode(),
    };
    let _ = draw_filtered(surface.canvas, &part, (device, coverage), mixing);
    ControlFlow::Continue(())
}

/// What [`filtered_image`] gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filtered {
    /// The texture itself.
    Texture,
    /// A filtered image of the cache, by its id.
    Cached(u64),
    /// The matrix filter's `join` threw.
    Thrown,
}

/// The texture `texture` at `index` through the clip's color transform,
/// then its color matrix filter, from the cache of filtered images.
fn filtered_image(
    surface: &mut Surface<'_>,
    (index, texture): (usize, &Pixmap),
    (color_transform, color_filter): (Option<&ColorTransform>, Option<&ColorFilter>),
) -> Filtered {
    let mut current = None;
    if let Some(transform) = color_transform {
        let (key, matrix) = transform.resolve(surface.arrays);
        current = surface
            .cache
            .get_or_make((Source::Texture(index), key), surface.time, |_| {
                Some(matrix.apply(texture))
            });
    }
    if let Some(filter) = color_filter {
        let (key, matrix) = resolve_matrix(filter, surface.arrays);
        let source = current.map_or(Source::Texture(index), Source::Filtered);
        let made = surface
            .cache
            .get_or_make((source, key), surface.time, |cache| {
                let image = match current {
                    Some(id) => cache.image(id)?,
                    None => texture,
                };
                Some(matrix?.apply(image))
            });
        let Some(made) = made else {
            return Filtered::Thrown;
        };
        current = Some(made);
    }
    current.map_or(Filtered::Texture, Filtered::Cached)
}

/// The point `(x, y)` through `matrix`.
fn apply(matrix: Matrix, (horizontal, vertical): (f64, f64)) -> (f64, f64) {
    (
        matrix.scale_x * horizontal + matrix.skew_x * vertical + matrix.translate_x,
        matrix.skew_y * horizontal + matrix.scale_y * vertical + matrix.translate_y,
    )
}

/// The canvas's pixels `(left, top, right, bottom)` a rectangle
/// `(x, y, width, height)` that `matrix` keeps a rectangle covers without
/// smoothing, as Skia rounds its edges: each to `floor(edge + 0.5)`.
fn snapped_rectangle(
    matrix: Matrix,
    (left, top, width, height): (f64, f64, f64, f64),
) -> (f64, f64, f64, f64) {
    let (first_x, first_y) = apply(matrix, (left, top));
    let (second_x, second_y) = apply(matrix, (left + width, top + height));
    let snap = |edge: f64| (edge + 0.5).floor();
    (
        snap(first_x.min(second_x)),
        snap(first_y.min(second_y)),
        snap(first_x.max(second_x)),
        snap(first_y.max(second_y)),
    )
}

/// Whether the canvas smooths the edges of an image drawn into a
/// rectangle of `size` under `matrix`: where the matrix turns or skews
/// it, or the rectangle covers less than a pixel across or down.
fn is_smoothed(matrix: Matrix, (width, height): (f64, f64)) -> bool {
    let stays_rectangle = (matrix.skew_x == 0.0 && matrix.skew_y == 0.0)
        || (matrix.scale_x == 0.0 && matrix.scale_y == 0.0);
    if !stays_rectangle {
        return true;
    }
    let across = (matrix.scale_x * width)
        .abs()
        .max((matrix.skew_y * width).abs());
    let down = (matrix.scale_y * height)
        .abs()
        .max((matrix.skew_x * height).abs());
    across < 1.0 || down < 1.0
}

/// [`ShapeRectangle`] drawn under `context`: the canvas's `rect` in
/// single precision (`CanvasPath::rect`), filled, then stroked.
fn draw_shape(canvas: &mut Pixmap, context: Context, shape: &ShapeRectangle) -> Option<()> {
    use crate::desktop::game::display::paths::{
        Target, color_paint, fill_polygon, stroke_rectangle,
    };
    let (left, top, width, height) = shape.rectangle;
    let (left, top, width, height) = (
        left.to_f32()?,
        top.to_f32()?,
        width.to_f32()?,
        height.to_f32()?,
    );
    let (right, bottom) = (left + width, top + height);
    let mut target = Target {
        canvas,
        matrix: context.matrix,
        alpha: context.alpha,
        blending: context.blending,
    };
    if let Some(paint) = color_paint(shape.fill, context.alpha) {
        fill_polygon(
            &mut target,
            &[(left, top), (right, top), (right, bottom), (left, bottom)],
            None,
            &paint,
        )?;
    }
    if let Some((stroke_width, color)) = shape.stroke
        && let Some(paint) = color_paint(color, context.alpha)
    {
        stroke_rectangle(
            &mut target,
            (left, top, right, bottom),
            stroke_width.to_f32()?,
            &paint,
        )?;
    }
    Some(())
}

/// [`ShapePolygon`] drawn under `context`.
fn draw_polygon(canvas: &mut Pixmap, context: Context, shape: &ShapePolygon) -> Option<()> {
    use crate::desktop::game::display::paths::{Target, color_paint, fill_polygon};
    let points: Option<Vec<(f32, f32)>> = shape
        .points
        .iter()
        .map(|(horizontal, vertical)| Some((horizontal.to_f32()?, vertical.to_f32()?)))
        .collect();
    let mut target = Target {
        canvas,
        matrix: context.matrix,
        alpha: context.alpha,
        blending: context.blending,
    };
    if let Some(paint) = color_paint(shape.fill, context.alpha) {
        fill_polygon(&mut target, &points?, None, &paint)?;
    }
    Some(())
}

/// [`ShapeRoundRect`] drawn under `context`.
fn draw_round_rect(canvas: &mut Pixmap, context: Context, shape: &ShapeRoundRect) -> Option<()> {
    use crate::desktop::game::display::paths::{Target, color_paint, fill_round_rect};
    let (left, top, width, height) = shape.rectangle;
    let rectangle = (
        left.to_f32()?,
        top.to_f32()?,
        width.to_f32()?,
        height.to_f32()?,
    );
    let mut target = Target {
        canvas,
        matrix: context.matrix,
        alpha: context.alpha,
        blending: context.blending,
    };
    if let Some(paint) = color_paint(shape.fill, context.alpha) {
        fill_round_rect(&mut target, rectangle, shape.radius.to_f32()?, &paint)?;
    }
    Some(())
}

/// [`ShapeGradient`] drawn under `context`.
fn draw_gradient(canvas: &mut Pixmap, context: Context, shape: &ShapeGradient) -> Option<()> {
    use crate::desktop::game::display::paths::{
        AlphaLinearGradient, Paint as PathPaint, Target, fill_polygon,
    };
    let (left, top, width, height) = shape.rectangle;
    let (left, top, width, height) = (
        left.to_f32()?,
        top.to_f32()?,
        width.to_f32()?,
        height.to_f32()?,
    );
    let (right, bottom) = (left + width, top + height);
    let gradient = AlphaLinearGradient {
        start: (shape.start.0.to_f32()?, shape.start.1.to_f32()?),
        end: (shape.end.0.to_f32()?, shape.end.1.to_f32()?),
        colors: shape.colors,
    };
    let mut target = Target {
        canvas,
        matrix: context.matrix,
        alpha: context.alpha,
        blending: context.blending,
    };
    fill_polygon(
        &mut target,
        &[(left, top), (right, top), (right, bottom), (left, bottom)],
        None,
        &PathPaint::AlphaLinear(gradient),
    )
}

/// [`StrokeSegments`] drawn under `context`.
fn draw_segments(canvas: &mut Pixmap, context: Context, lines: &StrokeSegments) -> Option<()> {
    use crate::desktop::game::display::paths::{Segment as PathSegment, Target, stroke_segments};
    let single: Option<Vec<PathSegment>> = lines
        .segments
        .iter()
        .map(|(start, end)| {
            Some((
                (start.0.to_f32()?, start.1.to_f32()?),
                (end.0.to_f32()?, end.1.to_f32()?),
            ))
        })
        .collect();
    let mut target = Target {
        canvas,
        matrix: context.matrix,
        alpha: context.alpha,
        blending: context.blending,
    };
    stroke_segments(&mut target, &single?, lines.width.to_f32()?, lines.color)
}

/// `rect` then `fill` of one color under `context`, smoothed at the
/// edges.
fn fill_rectangle(canvas: &mut Pixmap, context: Context, fill: &RectangleFill) {
    let (left, top, width, height) = fill.rectangle;
    let Some(transform) = context.matrix.to_transform() else {
        return;
    };
    let (Some(left), Some(top), Some(right), Some(bottom)) = (
        left.to_f32(),
        top.to_f32(),
        (left + width).to_f32(),
        (top + height).to_f32(),
    ) else {
        return;
    };
    let mut path = PathBuilder::new();
    path.move_to(left, top);
    path.line_to(right, top);
    path.line_to(right, bottom);
    path.line_to(left, bottom);
    path.close();
    let Some(path) = path.finish() else {
        return;
    };
    let [red, green, blue, alpha] = fill.color;
    let mut paint = Paint::default();
    paint.set_color_rgba8(red, green, blue, alpha);
    paint.anti_alias = true;
    paint.blend_mode = context.blending.blend_mode();
    if let Some(opacity) = context.alpha.to_f32() {
        paint.shader.apply_opacity(opacity);
    }
    canvas.fill_path(&path, &paint, FillRule::Winding, transform, None);
}

/// The pixels of `texture` the bilinear filter reads for the source
/// rectangle: its whole pixels and one more on each side, within the
/// texture, as a pixmap of their own, with the place of its corner in the
/// texture.
fn source_part(
    texture: &Pixmap,
    (left, top, width, height): (f64, f64, f64, f64),
) -> Option<(Pixmap, (f64, f64))> {
    let first_column = (left.floor() - 1.0).max(0.0);
    let first_row = (top.floor() - 1.0).max(0.0);
    let end_column = ((left + width).ceil() + 1.0).min(f64::from(texture.width()));
    let end_row = ((top + height).ceil() + 1.0).min(f64::from(texture.height()));
    let rectangle = tiny_skia::IntRect::from_ltrb(
        first_column.to_i32()?,
        first_row.to_i32()?,
        end_column.to_i32()?,
        end_row.to_i32()?,
    )?;
    Some((texture.clone_rect(rectangle)?, (first_column, first_row)))
}

#[cfg(test)]
mod tests;
