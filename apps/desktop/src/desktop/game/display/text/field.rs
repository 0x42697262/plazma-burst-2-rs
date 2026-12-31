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
//! The text is drawn into a layer of the bounds the filter needs to
//! fill the canvas, as Skia's canvas makes the layer of a filtered draw
//! (`getInputBounds` of the canvas's bounds): each drop shadow, last
//! first, needs the bounds it fills joined with its blur's (its kernel
//! of `ceil(3·σ)` around its translation's, which is the bounds moved
//! back by the offset, floored and ceiled within 0.001, and widened by a
//! pixel for its linear sampling). The shadows are computed there, then
//! cut to the canvas.
//!
//! # Incomplete
//! `htmlText` (its colored parts and stickers) and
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
    expect(
        dead_code,
        reason = "The labels and values are centered, the captions left; the tests draw right"
    )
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

/// `kRoundEpsilon`: how near a mapped side may come to a whole pixel and
/// be taken as it.
const ROUND_EPSILON: f64 = 0.001;

/// `IsEffectivelyIdentity`: the largest deviation that is no blur.
const IDENTITY_SIGMA: f32 = 0.03;

/// The pixel the linear sampling of a translation reads beyond its
/// bounds.
const SAMPLING_OUTSET: i64 = 1;

/// Integer bounds `(left, top, right, bottom)` in the canvas's pixels.
type PixelBounds = (i64, i64, i64, i64);

impl Shadow {
    /// `getBoundsExtension`.
    fn extension(&self) -> f64 {
        self.offset.0.abs().max(self.offset.1.abs()) + self.blur
    }

    /// The bounds the shadow's input must cover for it to fill `desired`
    /// (`SkMergeImageFilter::onGetInputLayerBounds` of the drop shadow's
    /// graph: the input's own `desired` joined with the blur's kernel
    /// bounds of the translation's required input); `None` where a side
    /// does not fit.
    fn input_bounds(&self, desired: PixelBounds) -> Option<PixelBounds> {
        let (offset_x, offset_y) = (
            f64::from(self.offset.0.to_f32()?),
            f64::from(self.offset.1.to_f32()?),
        );
        let side = |value: i64| value.to_f64();
        let floor = |value: f64| (value + ROUND_EPSILON).floor().to_i64();
        let ceil = |value: f64| (value - ROUND_EPSILON).ceil().to_i64();
        let translated = (
            floor(side(desired.0)? - offset_x)? - SAMPLING_OUTSET,
            floor(side(desired.1)? - offset_y)? - SAMPLING_OUTSET,
            ceil(side(desired.2)? - offset_x)? + SAMPLING_OUTSET,
            ceil(side(desired.3)? - offset_y)? + SAMPLING_OUTSET,
        );
        let sigma = self.blur.to_f32()?;
        let radius = if sigma <= IDENTITY_SIGMA {
            0
        } else {
            (3.0 * sigma).ceil().to_i64()?
        };
        Some((
            desired.0.min(translated.0 - radius),
            desired.1.min(translated.1 - radius),
            desired.2.max(translated.2 + radius),
            desired.3.max(translated.3 + radius),
        ))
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
    /// `color`, red, green, blue and alpha.
    pub(crate) color: [u8; 4],
    /// `filters`, in order.
    pub(crate) shadows: &'text [Shadow],
    /// `letterSpacing` in pixels, which `writeText` sets on the context
    /// where it is not 0.
    pub(crate) letter_spacing: f64,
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
    let spacing = field.letter_spacing.to_f32()?;
    let measured = font.measure(field.text, (size, spacing));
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
    let canvas_bounds = (
        0,
        0,
        i64::try_from(canvas_width).ok()?,
        i64::try_from(canvas_height).ok()?,
    );
    let mut needed = canvas_bounds;
    if has_filter {
        for shadow in field.shadows.iter().rev() {
            needed = shadow.input_bounds(needed)?;
        }
    }
    let (left_margin, top_margin) = (
        usize::try_from((-needed.0).max(0)).ok()?,
        usize::try_from((-needed.1).max(0)).ok()?,
    );
    let (right_margin, bottom_margin) = (
        usize::try_from((needed.2 - canvas_bounds.2).max(0)).ok()?,
        usize::try_from((needed.3 - canvas_bounds.3).max(0)).ok()?,
    );
    let mut layer = Layer::new(
        canvas_width + left_margin + right_margin,
        canvas_height + top_margin + bottom_margin,
    );
    font.fill_text(
        &mut layer,
        (field.text, size, spacing),
        (
            (
                translate.0 + left_margin.to_f32()?,
                translate.1 + top_margin.to_f32()?,
            ),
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
        let (column, row) = (
            index % canvas_width + left_margin,
            index / canvas_width + top_margin,
        );
        let [red, green, blue, alpha] = *layer.pixels.get(row * layer.width + column)?;
        *slot = PremultipliedColorU8::from_rgba(red, green, blue, alpha)?;
    }
    Some((canvas, (left - outline, top - outline)))
}

/// The opaque black a fill style keeps where a text does not parse:
/// the precached canvas's context is new (its size was set), and
/// `writeText` sets `fillStyle` inside its own `save`.
const DEFAULT_FILL: [u8; 4] = [0, 0, 0, 0xFF];

/// The color of a CSS hex color as the pinned browser parses it
/// (`ParseHexColor`): `#` and 3, 4, 6 or 8 hexadecimal digits of either
/// case, red, green, blue and alpha (a short form's digit doubled,
/// `d·17`), the alpha opaque where it is not given; `None` for any other
/// text. Every color the page gives a text field is such a text: the
/// `#RRGGBB` of the name colors, case 232 and the defaults, and the
/// `#RRGGBBAA` of the HUD's constants (`#EEF9FF7F`, `#ffffff66`).
pub(crate) fn hex_color(text: &str) -> Option<[u8; 4]> {
    let digits = text.strip_prefix('#')?;
    let nibble = |at: usize| -> Option<u8> {
        let character = digits.get(at..=at)?;
        u8::from_str_radix(character, 16).ok()
    };
    let byte = |at: usize| Some(nibble(at)? * 16 + nibble(at + 1)?);
    let short = |at: usize| Some(nibble(at)? * 17);
    match digits.len() {
        3 => Some([short(0)?, short(1)?, short(2)?, u8::MAX]),
        4 => Some([short(0)?, short(1)?, short(2)?, short(3)?]),
        6 => Some([byte(0)?, byte(2)?, byte(4)?, u8::MAX]),
        8 => Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => None,
    }
}

/// `ctx.fillStyle = text` in `writeText`: the color of a hex color
/// ([`hex_color`]), else the fill style left as it was, opaque black.
pub(crate) fn fill_color(text: &str) -> [u8; 4] {
    hex_color(text).unwrap_or(DEFAULT_FILL)
}
