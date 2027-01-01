//! A graphics that precaches its drawing, as a `Sprite`'s graphics does
//! (`new Graphics()`, `attemptPrecaching` on, scale 1): its operations
//! are drawn once into a canvas of its bounds, the bounds widened from
//! `(0, 0, 0, 0)` by each `moveTo` and `lineTo` and then floored and
//! ceiled, and the clip draws that canvas with `drawImage` at the bounds'
//! top left corner.
//!
//! A bitmap fill (`beginBitmapFill(image, matrix)`, `moveTo`, `lineTo`,
//! `endFill`) moves the canvas's context by the matrix's translation,
//! fills the path with the image's pattern (`repeat`) anchored there and
//! moves the context back.
use num_traits::ToPrimitive;
use pb2_game::map_load::level::EdgePanel;
use tiny_skia::{
    FillRule, FilterQuality, Paint, PathBuilder, Pattern, Pixmap, Shader, SpreadMode, Transform,
};

/// A precached graphics: its canvas and where the clip draws it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Precached {
    /// The canvas, one pixel a unit.
    pub(crate) canvas: Pixmap,
    /// `bounds.x1` and `bounds.y1`, where its top left corner goes.
    pub(crate) origin: (f64, f64),
}

/// One bitmap fill of a precached graphics: its image (`None` where it
/// is not loaded, which draws nothing, as an image that failed to load
/// does), its matrix's translation and its four corners.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fill<'image> {
    /// The image.
    pub(crate) texture: Option<&'image Pixmap>,
    /// The matrix's `tx` and `ty`, `(0, 0)` without a matrix.
    pub(crate) translate: (f64, f64),
    /// The corners in drawing order.
    pub(crate) corners: [(f64, f64); 4],
}

/// The bounds `moveTo` and `lineTo` widen from `(0, 0, 0, 0)`: left,
/// top, right, bottom.
fn bounds(fills: &[Fill<'_>]) -> (f64, f64, f64, f64) {
    fills.iter().flat_map(|fill| fill.corners).fold(
        (0.0, 0.0, 0.0, 0.0),
        |(left, top, right, bottom), (horizontal, vertical)| {
            (
                left.min(horizontal),
                top.min(vertical),
                right.max(horizontal),
                bottom.max(vertical),
            )
        },
    )
}

/// Draw the bitmap fills `panels` into a precache canvas, each with the
/// image `image(texture)` gives; a fill whose image is not loaded draws
/// nothing, as an image that failed to load does. `None` where the
/// bounds are a point (the graphics draws nothing) or the canvas cannot
/// be made.
pub(crate) fn precache<'image>(
    panels: &[EdgePanel],
    image: &dyn Fn(&str) -> Option<&'image Pixmap>,
) -> Option<Precached> {
    let fills: Vec<Fill<'image>> = panels
        .iter()
        .map(|panel| Fill {
            texture: image(panel.texture),
            translate: panel.translate,
            corners: panel.corners,
        })
        .collect();
    precache_fills(&fills)
}

/// Draw the bitmap fills `fills` into a precache canvas; `None` where the
/// bounds are a point (the graphics draws nothing) or the canvas cannot
/// be made.
pub(crate) fn precache_fills(fills: &[Fill<'_>]) -> Option<Precached> {
    let (left, top, right, bottom) = bounds(fills);
    #[expect(clippy::float_cmp, reason = "The canvas code compares exactly")]
    let is_point = left == right && top == bottom;
    if is_point {
        return None;
    }
    let (left, top, right, bottom) = (left.floor(), top.floor(), right.ceil(), bottom.ceil());
    let width = (right - left).max(1.0).to_u32()?;
    let height = (bottom - top).max(1.0).to_u32()?;
    let mut canvas = Pixmap::new(width, height)?;
    for fill in fills {
        let Some(texture) = fill.texture else {
            continue;
        };
        fill_panel(&mut canvas, (left, top), fill, texture);
    }
    Some(Precached {
        canvas,
        origin: (left, top),
    })
}

/// Draw one snow drift sprite's `drawRoundRect(left, top, rad, rad, rad)`
/// circles in `color` into a precached 1x canvas (`new Sprite()`).
pub(crate) fn precache_snow(rects: &[(f64, f64, f64)], color: [u8; 3]) -> Option<Precached> {
    use crate::desktop::game::display::paths::{Paint as PathPaint, Target, fill_round_rect};
    use crate::desktop::game::display::{Blending, Matrix};
    let (left, top, right, bottom) = rects.iter().fold(
        (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64),
        |(left, top, right, bottom), (rect_left, rect_top, radius)| {
            (
                left.min(*rect_left),
                top.min(*rect_top),
                right.max(*rect_left + *radius),
                bottom.max(*rect_top + *radius),
            )
        },
    );
    #[expect(clippy::float_cmp, reason = "The canvas code compares exactly")]
    let is_point = left == right && top == bottom;
    if is_point {
        return None;
    }
    let (left, top, right, bottom) = (left.floor(), top.floor(), right.ceil(), bottom.ceil());
    let width = (right - left).max(1.0).to_u32()?;
    let height = (bottom - top).max(1.0).to_u32()?;
    let mut canvas = Pixmap::new(width, height)?;
    let mut target = Target {
        canvas: &mut canvas,
        matrix: Matrix::IDENTITY.translate(-left, -top),
        alpha: 1.0,
        blending: Blending::Normal,
    };
    let paint = PathPaint::Solid(color);
    for (rect_left, rect_top, radius) in rects {
        let rectangle = (
            rect_left.to_f32()?,
            rect_top.to_f32()?,
            radius.to_f32()?,
            radius.to_f32()?,
        );
        fill_round_rect(&mut target, rectangle, radius.to_f32()?, &paint)?;
    }
    Some(Precached {
        canvas,
        origin: (left, top),
    })
}

/// One bitmap fill: the context moved by `-origin` and the matrix's
/// translation, the corners less that translation, the pattern anchored
/// at the moved origin; smoothed as the canvas samples a pattern.
fn fill_panel(canvas: &mut Pixmap, origin: (f64, f64), panel: &Fill<'_>, texture: &Pixmap) {
    let (offset_horizontal, offset_vertical) = panel.translate;
    let moved_horizontal = -origin.0 + offset_horizontal;
    let moved_vertical = -origin.1 + offset_vertical;
    let (Some(shift_horizontal), Some(shift_vertical)) =
        (moved_horizontal.to_f32(), moved_vertical.to_f32())
    else {
        return;
    };
    let mut path = PathBuilder::new();
    for (index, (horizontal, vertical)) in panel.corners.iter().enumerate() {
        let (Some(local_horizontal), Some(local_vertical)) = (
            (horizontal - offset_horizontal).to_f32(),
            (vertical - offset_vertical).to_f32(),
        ) else {
            return;
        };
        if index == 0 {
            path.move_to(local_horizontal, local_vertical);
        } else {
            path.line_to(local_horizontal, local_vertical);
        }
    }
    path.close();
    let Some(path) = path.finish() else {
        return;
    };
    let shader: Shader<'_> = Pattern::new(
        texture.as_ref(),
        SpreadMode::Repeat,
        FilterQuality::Bilinear,
        1.0,
        Transform::identity(),
    );
    let paint = Paint {
        shader,
        anti_alias: true,
        ..Paint::default()
    };
    let transform = Transform::from_translate(shift_horizontal, shift_vertical);
    canvas.fill_path(&path, &paint, FillRule::Winding, transform, None);
}
