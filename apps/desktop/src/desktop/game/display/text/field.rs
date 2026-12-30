//! The page's `TextField` of one plain text (`text`, not `htmlText`), as
//! its `UpdateGraphics` draws it into a precached graphics: where the
//! text is truthy and the field has filters, `setFilter` of the filters'
//! CSS (a chain of `drop-shadow`s) widening the graphics' outline by
//! their bounds extensions (`max(|x|, |y|) + blur` each); then
//! `writeText`, whose `measureText` widens the bounds from
//! `(0, 0, 0, 0)` by the text's ink box (`actualBoundingBox*`, moved by
//! the alignment). `UpdateBitmapIfNeeded` floors and ceils the bounds,
//! makes a canvas of the bounds plus the outline on each side, moves the
//! context by minus the bounds' corner plus the outline, and draws the
//! text at `(0, 0)` with the field's font, alignment and color, through
//! the filter; the clip draws the canvas at the corner minus the outline.
//! The filter's shadows are computed past the canvas's edges (a shadow
//! moved inwards reads them, as Skia evaluates a filter over what its
//! output needs), then cut to the canvas.
//!
//! # Incomplete
//! Letter spacing, `htmlText` (its colored parts and stickers) and
//! `applyCustomFlashFontAntialias` are not drawn; only drop shadows are
//! filters, and colors are `#RRGGBB`.
use crate::desktop::game::display::text::Font;
use crate::desktop::game::display::text::shadow::{Layer, drop_shadow};
use num_traits::ToPrimitive;
use tiny_skia::{Pixmap, PremultipliedColorU8};

/// `textAlign`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "The labels are centered; the tests draw left")
)]
pub(crate) enum Align {
    /// `left`.
    Left,
    /// `center`.
    Center,
    /// `right`.
    Right,
}

/// A `DropShadowFilter(x, y, r, c)`: its offset, blur and color, red,
/// green, blue and alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shadow {
    /// `x`, `y`.
    pub(crate) offset: (f64, f64),
    /// `r`, the CSS blur (a standard deviation).
    pub(crate) blur: f64,
    /// `c`.
    pub(crate) color: [u8; 4],
}

impl Shadow {
    /// `getBoundsExtension`.
    fn extension(&self) -> f64 {
        self.offset.0.abs().max(self.offset.1.abs()) + self.blur
    }
}

/// A text field to draw.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Field<'text> {
    /// The text as `measureText` reads it.
    pub(crate) text: &'text str,
    /// Whether the field's `_text` is truthy (an empty text or the number
    /// 0 sets no filter).
    pub(crate) is_truthy: bool,
    /// The font size in pixels (`font`'s `px`).
    pub(crate) size: f64,
    /// `align`.
    pub(crate) align: Align,
    /// `color`.
    pub(crate) color: [u8; 3],
    /// `filters`, in order.
    pub(crate) shadows: &'text [Shadow],
}

/// The precached canvas of `field` drawn with `font` and where the clip
/// draws it, `(x1 - outline, y1 - outline)`; `None` where its graphics'
/// bounds are a point (`drawOnto` draws nothing) or the canvas cannot be
/// made.
pub(crate) fn precache(font: &mut Font, field: &Field<'_>) -> Option<(Pixmap, (f64, f64))> {
    let size = field.size.to_f32()?;
    let mut outline = 0.0;
    let has_filter = field.is_truthy && !field.shadows.is_empty();
    if has_filter {
        for shadow in field.shadows {
            outline += shadow.extension();
        }
    }
    let measured = font.measure(field.text, size);
    let width = f64::from(measured.width);
    let align_shift = match field.align {
        Align::Left => 0.0,
        Align::Center => width / 2.0,
        Align::Right => width,
    };
    let (mut left, mut top, mut right, mut bottom) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    if let Some((ink_left, ink_top, ink_right, ink_bottom)) = measured.ink {
        let box_left = -f64::from(ink_left) + align_shift;
        let box_right = f64::from(ink_right) - align_shift;
        let ascent = -f64::from(ink_top);
        let descent = f64::from(ink_bottom);
        left = left.min(-box_left);
        top = top.min(-ascent);
        right = right.max(box_right);
        bottom = bottom.max(descent);
    }
    #[expect(clippy::float_cmp, reason = "The page compares exactly")]
    let is_point = left == right && top == bottom;
    if is_point {
        return None;
    }
    let (left, top, right, bottom) = (left.floor(), top.floor(), right.ceil(), bottom.ceil());
    let canvas_width = (right - left + outline * 2.0).max(1.0).trunc().to_usize()?;
    let canvas_height = (bottom - top + outline * 2.0).max(1.0).trunc().to_usize()?;
    let translate = ((-left + outline).to_f32()?, (-top + outline).to_f32()?);
    let origin_x = match field.align {
        Align::Left => 0.0,
        Align::Center => -(width / 2.0),
        Align::Right => -width,
    };
    let mut margin = 0_usize;
    if has_filter {
        for shadow in field.shadows {
            let reach = shadow.offset.0.abs().max(shadow.offset.1.abs()).ceil() + 1.0;
            margin += reach.to_usize()?;
        }
    }
    let margin_shift = margin.to_f32()?;
    let mut layer = Layer::new(canvas_width + 2 * margin, canvas_height + 2 * margin);
    font.fill_text(
        &mut layer,
        (field.text, size),
        (
            (translate.0 + margin_shift, translate.1 + margin_shift),
            (origin_x.to_f32()?, 0.0),
        ),
        field.color,
    );
    if has_filter {
        for shadow in field.shadows {
            let alpha = f32::from(shadow.color[3]) / 255.0;
            let premultiplied = [
                f32::from(shadow.color[0]) / 255.0 * alpha,
                f32::from(shadow.color[1]) / 255.0 * alpha,
                f32::from(shadow.color[2]) / 255.0 * alpha,
                alpha,
            ];
            layer = drop_shadow(
                &layer,
                (shadow.offset.0.to_f32()?, shadow.offset.1.to_f32()?),
                shadow.blur.to_f32()?,
                premultiplied,
            );
        }
    }
    let mut canvas = Pixmap::new(
        u32::try_from(canvas_width).ok()?,
        u32::try_from(canvas_height).ok()?,
    )?;
    for (index, slot) in canvas.pixels_mut().iter_mut().enumerate() {
        let (column, row) = (index % canvas_width + margin, index / canvas_width + margin);
        let [red, green, blue, alpha] = *layer.pixels.get(row * layer.width + column)?;
        *slot = PremultipliedColorU8::from_rgba(red, green, blue, alpha)?;
    }
    Some((canvas, (left - outline, top - outline)))
}

/// The color of a CSS `#RRGGBB` text, `None` for any other.
pub(crate) fn hex_color(text: &str) -> Option<[u8; 3]> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}
