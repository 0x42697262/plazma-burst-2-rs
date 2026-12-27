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
pub(crate) mod color;
pub(crate) mod precache;
pub(crate) mod sheet;
pub(crate) mod sky;
pub(crate) mod stage;
pub(crate) mod walls;

use crate::desktop::game::display::color::ColorTransform;
use num_traits::ToPrimitive;
use tiny_skia::{
    BlendMode, FillRule, FilterQuality, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Transform,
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

/// One drawing of a clip's graphics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Operation {
    /// A part of a texture.
    Image(DrawImage),
    /// A filled rectangle.
    Fill(RectangleFill),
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
            children: Vec::new(),
        }
    }
}

/// The bounds of a graphics' operations as its `drawImage` and
/// `drawRect` widen them from `(0, 0, 0, 0)`: a graphics whose bounds are
/// a point draws nothing.
fn bounds(operations: &[Operation]) -> (f64, f64, f64, f64) {
    operations.iter().fold(
        (0.0, 0.0, 0.0, 0.0),
        |(left, top, right, bottom), operation| {
            let (horizontal, vertical, width, height) = match operation {
                Operation::Image(image) => image.destination,
                Operation::Fill(fill) => fill.rectangle,
            };
            (
                left.min(horizontal),
                top.min(vertical),
                right.max(horizontal + width),
                bottom.max(vertical + height),
            )
        },
    )
}

/// The context inside `clip`, as the clip sets it before it draws.
#[expect(clippy::float_cmp, reason = "The canvas code compares exactly")]
pub(crate) fn enter(context: Context, clip: &Clip) -> Context {
    let mut inside = context;
    if clip.round_position {
        inside.matrix = inside
            .matrix
            .translate(round_half_up(clip.horizontal), round_half_up(clip.vertical));
    } else if clip.horizontal != 0.0 || clip.vertical != 0.0 {
        inside.matrix = inside.matrix.translate(clip.horizontal, clip.vertical);
    }
    if clip.rotation != 0.0 {
        inside.matrix = inside
            .matrix
            .rotate(clip.rotation / HALF_TURN * core::f64::consts::PI);
    }
    if clip.scale_x != 1.0 || clip.scale_y != 1.0 {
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
pub(crate) fn render_recursively(
    clip: &Clip,
    context: Context,
    canvas: &mut Pixmap,
    textures: &[Option<Pixmap>],
) {
    if !clip.visible {
        return;
    }
    if clip.alpha <= 0.0 {
        return;
    }
    let inside = enter(context, clip);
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
                }
            }
        }
    }
    for child in &clip.children {
        render_recursively(child, inside, canvas, textures);
    }
}

/// `drawImage` with nine arguments under `context`, sampled bilinearly as
/// a canvas with image smoothing on draws it; the image through the
/// clip's color transform where it has one.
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
    let Some(mut part) = source_part(texture, operation.source) else {
        return;
    };
    if let Some(transform) = color_transform {
        part = transform.apply(&part);
    }
    let placed = context
        .matrix
        .translate(left, top)
        .scale(width / source_width, height / source_height)
        .translate(
            source_left - source_left.floor(),
            source_top - source_top.floor(),
        );
    let Some(transform) = placed.to_transform() else {
        return;
    };
    let paint = PixmapPaint {
        opacity: context.alpha.to_f32().unwrap_or(1.0),
        blend_mode: context.blending.blend_mode(),
        quality: FilterQuality::Bilinear,
    };
    canvas.draw_pixmap(0, 0, part.as_ref(), &paint, transform, None);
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

/// The source rectangle of `texture` as a pixmap of its own, from its
/// whole pixels.
fn source_part(texture: &Pixmap, source: (f64, f64, f64, f64)) -> Option<Pixmap> {
    let (left, top, width, height) = source;
    let rectangle = Rect::from_xywh(
        left.floor().to_f32()?,
        top.floor().to_f32()?,
        width.ceil().to_f32()?,
        height.ceil().to_f32()?,
    )?;
    texture.clone_rect(rectangle.round()?)
}

#[cfg(test)]
mod tests;
