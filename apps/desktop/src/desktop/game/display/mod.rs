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
pub(crate) mod color;
pub(crate) mod decors;
pub(crate) mod lights;
pub(crate) mod precache;
pub(crate) mod sheet;
pub(crate) mod sheets;
pub(crate) mod sky;
pub(crate) mod stage;
pub(crate) mod walls;

use crate::desktop::game::display::color::ColorTransform;
use num_traits::ToPrimitive;
use std::ops::ControlFlow;
use tiny_skia::{
    BlendMode, FillRule, FilterQuality, Mask, Paint, PathBuilder, Pattern, Pixmap, Rect, Shader,
    SpreadMode, Transform,
};

/// Degrees in half a turn.
const HALF_TURN: f64 = 180.0;

/// How a clip's pixels mix with those under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "The sky blends normally; the layers that blend otherwise are drawn in shapes"
    )
)]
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

    /// `rotate(angle)`, in radians.
    pub(crate) fn rotate(self, angle: f64) -> Self {
        let (sine, cosine) = angle.sin_cos();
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
    /// `context2d_prerender_callback`, a far background's fill.
    pub(crate) prerender: Option<FarFill>,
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
            prerender: None,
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
                Operation::Bitmap(fill) => fill.corners,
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
    render_recording(clip, context, (canvas, textures), &mut Vec::new())
}

/// [`render_recursively`], recording in `occlusions` the result of each
/// occlusion test the drawing reaches, in order.
pub(crate) fn render_recording(
    clip: &Clip,
    context: Context,
    (canvas, textures): (&mut Pixmap, &[Option<Pixmap>]),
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
    if let Some(far) = &clip.prerender {
        far_fill(canvas, inside, far, textures)?;
    }
    if let Some(operations) = &clip.graphics {
        let (left, top, right, bottom) = bounds(operations);
        #[expect(clippy::float_cmp, reason = "The canvas code compares exactly")]
        let is_point = left == right && top == bottom;
        if !is_point {
            for operation in operations {
                match operation {
                    Operation::Image(image) => draw_image(
                        canvas,
                        inside,
                        (image, clip.color_transform.as_ref()),
                        textures,
                    ),
                    Operation::Fill(fill) => fill_rectangle(canvas, inside, fill),
                    Operation::Bitmap(fill) => fill_bitmap(canvas, inside, fill, textures),
                }
            }
        }
    }
    for child in &clip.children {
        render_recording(child, inside, (canvas, textures), occlusions)?;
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
    let (left, top, width, height) = far.rectangle;
    let Some(texture_index) = far.texture else {
        return ControlFlow::Break(());
    };
    let Some(Some(texture)) = textures.get(texture_index) else {
        return ControlFlow::Continue(());
    };
    let corners = rectangle_corners(far.rectangle);
    let (Some(clip_path), Some(clip_transform)) =
        (polygon(&corners, (0.0, 0.0)), context.matrix.to_transform())
    else {
        return ControlFlow::Continue(());
    };
    let Some(mut mask) = Mask::new(canvas.width(), canvas.height()) else {
        return ControlFlow::Continue(());
    };
    mask.fill_path(&clip_path, FillRule::Winding, true, clip_transform);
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
    let filled = rectangle_corners((
        (camera_horizontal / far.zoom + left) / scale,
        (camera_vertical / far.zoom + top) / scale,
        width / scale,
        height / scale,
    ));
    let (Some(path), Some(transform)) = (polygon(&filled, (0.0, 0.0)), matrix.to_transform())
    else {
        return ControlFlow::Continue(());
    };
    let paint = pattern_paint(texture, context);
    canvas.fill_path(&path, &paint, FillRule::Winding, transform, Some(&mask));
    ControlFlow::Continue(())
}

/// The stage's size a far background's image covers.
const FAR_COVER: (f64, f64) = (800.0, 400.0);

/// `drawImage` with nine arguments under `context`, sampled bilinearly as
/// a canvas with image smoothing on draws it: the destination rectangle
/// is filled with the image mapped onto it, the filter reading the
/// image's pixels around the source rectangle too, as the canvas's
/// specification asks, and clamping at the image's edges. The edges of
/// the rectangle are smoothed only where the transform turns or skews it
/// or it covers less than a pixel, as the canvas decides. The image goes
/// through the clip's color transform where it has one.
fn draw_image(
    canvas: &mut Pixmap,
    context: Context,
    (operation, color_transform): (&DrawImage, Option<&ColorTransform>),
    textures: &[Option<Pixmap>],
) {
    let Some(Some(texture)) = textures.get(operation.texture) else {
        return;
    };
    let (source_left, source_top, source_width, source_height) = operation.source;
    let (left, top, width, height) = operation.destination;
    let Some((mut part, (part_left, part_top))) = source_part(texture, operation.source) else {
        return;
    };
    if let Some(transform) = color_transform {
        part = transform.apply(&part);
    }
    let mut placed = Matrix::IDENTITY
        .translate(left, top)
        .scale(width / source_width, height / source_height)
        .translate(part_left - source_left, part_top - source_top);
    let device = context.matrix.multiply(placed);
    if let Some((moved, whole)) = fractional_translation(device)
        .and_then(|(fraction, whole)| Some((shifted(&part, fraction)?, whole)))
    {
        part = moved;
        placed = placed.translate(whole.0 - device.translate_x, whole.1 - device.translate_y);
    }
    let Some(opacity) = context.alpha.to_f32() else {
        return;
    };
    let anti_alias = is_smoothed(context.matrix, (width, height));
    let (rectangle, user, shader) = if anti_alias {
        (rectangle_of(operation.destination), context.matrix, placed)
    } else {
        (
            snapped_rectangle(context.matrix, operation.destination),
            Matrix::IDENTITY,
            context.matrix.multiply(placed),
        )
    };
    let (Some(rectangle), Some(shader_transform), Some(transform)) =
        (rectangle, shader.to_transform(), user.to_transform())
    else {
        return;
    };
    let paint = Paint {
        shader: Pattern::new(
            part.as_ref(),
            SpreadMode::Pad,
            FilterQuality::Bilinear,
            opacity,
            shader_transform,
        ),
        blend_mode: context.blending.blend_mode(),
        anti_alias,
        force_hq_pipeline: false,
    };
    canvas.fill_rect(rectangle, &paint, transform, None);
}

/// The canvas's pixels a rectangle `(x, y, width, height)` that `matrix`
/// keeps a rectangle covers without smoothing, as Skia rounds its edges:
/// each to `floor(edge + 0.5)`.
fn snapped_rectangle(
    matrix: Matrix,
    (left, top, width, height): (f64, f64, f64, f64),
) -> Option<Rect> {
    let corners = [(left, top), (left + width, top + height)].map(|(horizontal, vertical)| {
        (
            matrix.scale_x * horizontal + matrix.skew_x * vertical + matrix.translate_x,
            matrix.skew_y * horizontal + matrix.scale_y * vertical + matrix.translate_y,
        )
    });
    let [(first_x, first_y), (second_x, second_y)] = corners;
    let snap = |edge: f64| (edge + 0.5).floor().to_f32();
    Rect::from_ltrb(
        snap(first_x.min(second_x))?,
        snap(first_y.min(second_y))?,
        snap(first_x.max(second_x))?,
        snap(first_y.max(second_y))?,
    )
}

/// The fractional parts of the translation of `device`, a transform from
/// an image's pixels to the canvas's, and its whole parts, where it only
/// moves by a fraction of a pixel; `None` where it scales, turns, skews
/// or moves by whole pixels.
#[expect(clippy::float_cmp, reason = "Whether a transform only moves is exact")]
fn fractional_translation(device: Matrix) -> Option<((f64, f64), (f64, f64))> {
    let only_moves = device.scale_x == 1.0
        && device.scale_y == 1.0
        && device.skew_x == 0.0
        && device.skew_y == 0.0;
    let whole = (device.translate_x.floor(), device.translate_y.floor());
    let fraction = (device.translate_x - whole.0, device.translate_y - whole.1);
    let is_whole = fraction.0 == 0.0 && fraction.1 == 0.0;
    if !only_moves || is_whole || !fraction.0.is_finite() || !fraction.1.is_finite() {
        return None;
    }
    Some((fraction, whole))
}

/// The weight of the pixel before the sample of an image moved by
/// `fraction` of a pixel: the sample falls `1 - fraction` past it, which
/// the pinned browser's filter takes in sixteenths, rounded down
/// (`tools/oracle/fraction-draw.ts`: the drawings moved by 0.1, 0.2, 0.4
/// and 0.9 match the weights 1/16, 3/16, 6/16 and 14/16 alone).
fn previous_weight(fraction: f64) -> f64 {
    if fraction <= 0.0 {
        return 0.0;
    }
    let past = ((1.0 - fraction) * WEIGHT_STEPS).floor() / WEIGHT_STEPS;
    1.0 - past
}

/// The steps of a pixel the browser's bilinear filter weighs in.
const WEIGHT_STEPS: f64 = 16.0;

/// `image` moved by the fraction `(horizontal, vertical)` of a pixel and
/// sampled bilinearly at the canvas's pixel centers, as the browser's
/// bilinear filter samples an image the transform only moves by a
/// fraction (which tiny-skia samples nearest), the edges clamped: one
/// pixel wider and higher where it moves, its pixels at the whole part of
/// the move. A moved pixel `k` is `weight*image[k-1] +
/// (1-weight)*image[k]`, the weight of [`previous_weight`].
fn shifted(image: &Pixmap, (horizontal, vertical): (f64, f64)) -> Option<Pixmap> {
    let extra = |fraction: f64| u32::from(fraction > 0.0);
    let (width, height) = (image.width(), image.height());
    let mut moved = Pixmap::new(width + extra(horizontal), height + extra(vertical))?;
    let source = image.pixels();
    let at = |column: i64, row: i64| {
        let column = column.clamp(0, i64::from(width) - 1);
        let row = row.clamp(0, i64::from(height) - 1);
        let index = usize::try_from(row * i64::from(width) + column).ok()?;
        source.get(index).copied()
    };
    let (weight_x, weight_y) = (
        previous_weight(horizontal).to_f32()?,
        previous_weight(vertical).to_f32()?,
    );
    let moved_width = moved.width();
    for (index, pixel) in moved.pixels_mut().iter_mut().enumerate() {
        let column = i64::try_from(index).ok()? % i64::from(moved_width);
        let row = i64::try_from(index).ok()? / i64::from(moved_width);
        let corners = [
            (at(column - 1, row - 1)?, weight_x * weight_y),
            (at(column, row - 1)?, (1.0 - weight_x) * weight_y),
            (at(column - 1, row)?, weight_x * (1.0 - weight_y)),
            (at(column, row)?, (1.0 - weight_x) * (1.0 - weight_y)),
        ];
        let channel = |read: fn(tiny_skia::PremultipliedColorU8) -> u8| {
            let sum: f32 = corners
                .iter()
                .map(|(color, weight)| f32::from(read(*color)) * weight)
                .sum();
            sum.round().clamp(0.0, CHANNEL_TOP).to_u8()
        };
        let alpha = channel(tiny_skia::PremultipliedColorU8::alpha)?;
        let clamp = |value: Option<u8>| value.map(|found| found.min(alpha));
        *pixel = tiny_skia::PremultipliedColorU8::from_rgba(
            clamp(channel(tiny_skia::PremultipliedColorU8::red))?,
            clamp(channel(tiny_skia::PremultipliedColorU8::green))?,
            clamp(channel(tiny_skia::PremultipliedColorU8::blue))?,
            alpha,
        )?;
    }
    Some(moved)
}

/// The largest value of a channel.
const CHANNEL_TOP: f32 = 255.0;

/// The rectangle `(x, y, width, height)` in single precision.
fn rectangle_of((left, top, width, height): (f64, f64, f64, f64)) -> Option<Rect> {
    Rect::from_xywh(
        left.to_f32()?,
        top.to_f32()?,
        width.to_f32()?,
        height.to_f32()?,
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
