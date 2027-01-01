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
//! Stickers inside `htmlText` are measured for width only; only drop
//! shadows are filters.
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

/// Line height multiplier of a `TextField` (`line_height_extra_mult`).
const LINE_HEIGHT_MULTIPLIER: f64 = 1.2;

/// Sticker widths `TextField.STICKER_WIDTHS`, indexed from 1 to 18.
const STICKER_WIDTHS: [f64; 18] = [
    96.0, 96.0, 64.0, 160.0, 128.0, 160.0, 160.0, 160.0, 96.0, 128.0, 160.0, 160.0, 128.0, 160.0,
    96.0, 96.0, 160.0, 128.0,
];

/// Four neighbor offsets for `applyCustomFlashFontAntialias`:
/// `(+0.5, 0)`, `(-0.5, 0)`, `(0, +0.5)`, `(0, -0.5)` sample midway
/// between each pixel and its neighbor in the opposite direction.
const FLASH_ANTIALIAS_STEPS: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

/// A parsed piece of `htmlText`.
#[derive(Debug, Clone, PartialEq, Eq)]
enum HtmlPart {
    /// Text on `line` with an optional `#RRGGBB` color override.
    Text {
        line: usize,
        text: String,
        color: Option<[u8; 4]>,
    },
    /// Inline sticker frame `1..=18`.
    Sticker(usize),
}

/// A sticker placed inside a precached `htmlText` field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PlacedSticker {
    /// Frame number `1..=18` of part `stickers`.
    pub(crate) frame: usize,
    /// Horizontal offset in text-field units.
    pub(crate) horizontal: f64,
    /// Vertical center in text-field units (`y - line_height / 2`).
    pub(crate) vertical_center: f64,
}

/// Result of [`precache_html`]: the precached bitmap, its draw origin,
/// the unrounded graphics bounds `(x1, y1, x2, y2)` and any stickers.
#[derive(Debug)]
pub(crate) struct HtmlPrecached {
    /// The precached canvas (`None` when the bounds are a point).
    pub(crate) canvas: Option<(Pixmap, (f64, f64))>,
    /// Unrounded graphics bounds `(x1, y1, x2, y2)`.
    pub(crate) bounds: (f64, f64, f64, f64),
    /// Any inline stickers placed in left-aligned text.
    pub(crate) stickers: Vec<PlacedSticker>,
}

/// An `htmlText` field to precache.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HtmlField<'text> {
    /// Raw HTML text (`<font color="#RRGGBB">`, `\n`, `/s1`..`/s18`).
    pub(crate) html: &'text str,
    /// Font size in pixels (`font`'s `px`).
    pub(crate) size: f64,
    /// Alignment.
    pub(crate) align: Align,
    /// Default color, red, green, blue and alpha.
    pub(crate) color: [u8; 4],
    /// Drop-shadow filters, in order.
    pub(crate) shadows: &'text [Shadow],
    /// Letter spacing in pixels.
    pub(crate) letter_spacing: f64,
    /// Field scale `scaleX` (used when advancing past inline stickers).
    pub(crate) scale: f64,
    /// Whether `use_flash_custom_antialias` runs after drawing.
    pub(crate) custom_antialias: bool,
}

/// Restore `&lt;` and `&gt;` entities as `TextField` does.
fn restore_entities(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">")
}

/// Six-digit `#RRGGBB` check (`TextField.is6DigitHexCode`).
fn is_six_digit_hex(text: &str) -> bool {
    let Some(digits) = text.strip_prefix('#') else {
        return false;
    };
    digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// First quote (`"` or `'`) byte offset in `text` from `start`.
fn find_quote(text: &str, start: usize) -> Option<usize> {
    let slice = text.get(start..)?;
    let double = slice.find('"');
    let single = slice.find('\'');
    let offset = match (double, single) {
        (Some(first), Some(second)) => first.min(second),
        (Some(first), None) => first,
        (None, Some(second)) => second,
        (None, None) => return None,
    };
    Some(start + offset)
}

/// Parse `htmlText` into lines, colored spans and sticker tokens.
fn parse_html(raw: &str) -> Vec<HtmlPart> {
    let mut expanded = raw.to_owned();
    for frame in (1..=STICKER_WIDTHS.len()).rev() {
        let code = format!("/s{frame}");
        if expanded.contains(&code) {
            expanded = expanded.replace(&code, &format!("<s v=\"{frame}\" />"));
        }
    }
    let mut parts = Vec::new();
    let mut colors: Vec<Option<[u8; 4]>> = vec![None];
    for (line_index, line) in expanded.split('\n').enumerate() {
        let mut position = 0_usize;
        while position < line.len() {
            let Some(rel_open) = line.get(position..).and_then(|rest| rest.find('<')) else {
                break;
            };
            let open = position + rel_open;
            let Some(rel_close) = line.get(open..).and_then(|rest| rest.find('>')) else {
                break;
            };
            let close = open + rel_close;
            let after_open = open + 1;
            let search_start = line
                .get(after_open..)
                .and_then(|rest| rest.chars().next())
                .map_or(close, |character| after_open + character.len_utf8());
            let name_end = line
                .get(search_start..=close)
                .and_then(|slice| slice.find([' ', '/', '>']))
                .map_or(close, |offset| search_start + offset);
            let tag_name = line.get(after_open..name_end).unwrap_or_default();
            if open != position
                && let Some(segment) = line.get(position..open)
            {
                parts.push(HtmlPart::Text {
                    line: line_index,
                    text: restore_entities(segment),
                    color: colors.last().copied().flatten(),
                });
            }
            if tag_name == "font" {
                if let Some(first_quote) = find_quote(line, name_end)
                    && let Some(second_quote) = find_quote(line, first_quote + 1)
                    && let Some(color_text) = line.get(first_quote + 1..second_quote)
                    && is_six_digit_hex(color_text)
                    && let Some(parsed) = hex_color(color_text)
                {
                    colors.push(Some(parsed));
                }
            } else if tag_name == "/font" {
                if colors.len() > 1 {
                    colors.pop();
                }
            } else if tag_name == "s"
                && let Some(first_quote) = find_quote(line, name_end)
                && let Some(second_quote) = find_quote(line, first_quote + 1)
                && let Some(number_text) = line.get(first_quote + 1..second_quote)
                && let Ok(frame) = number_text.trim().parse::<usize>()
                && (1..=STICKER_WIDTHS.len()).contains(&frame)
            {
                parts.push(HtmlPart::Sticker(frame));
            }
            position = close + 1;
        }
        let tail = line.get(position..).unwrap_or_default();
        parts.push(HtmlPart::Text {
            line: line_index,
            text: restore_entities(tail),
            color: colors.last().copied().flatten(),
        });
    }
    parts
}

/// Multiply one channel by `alpha` (`SkMulDiv255Round`).
fn scale_by_alpha(channel: u8, alpha: u8) -> u8 {
    let product = u32::from(channel) * u32::from(alpha) + 128;
    u8::try_from((product + (product >> 8)) >> 8).unwrap_or(u8::MAX)
}

/// Apply `applyCustomFlashFontAntialias` to `canvas`: four shifted
/// bilinear `destination-in` passes of the initial snapshot at
/// `(±0.5, 0)` and `(0, ±0.5)`.
fn apply_flash_antialias(canvas: &mut Pixmap) {
    let width = usize::try_from(canvas.width()).unwrap_or(0);
    let height = usize::try_from(canvas.height()).unwrap_or(0);
    let copy: Vec<u8> = canvas.pixels().iter().map(|pixel| pixel.alpha()).collect();
    let max_col = i32::try_from(width.saturating_sub(1)).unwrap_or(0);
    let max_row = i32::try_from(height.saturating_sub(1)).unwrap_or(0);
    let sample_alpha = |column: i32, row: i32| -> u16 {
        let clamped_col = usize::try_from(column.clamp(0, max_col)).unwrap_or(0);
        let clamped_row = usize::try_from(row.clamp(0, max_row)).unwrap_or(0);
        copy.get(clamped_row * width + clamped_col)
            .copied()
            .map_or(0, u16::from)
    };
    for (step_x, step_y) in FLASH_ANTIALIAS_STEPS {
        let pixels = canvas.pixels_mut();
        for row in 0..height {
            let row_i32 = i32::try_from(row).unwrap_or(0);
            for column in 0..width {
                let col_i32 = i32::try_from(column).unwrap_or(0);
                let center = sample_alpha(col_i32, row_i32);
                let neighbor = sample_alpha(col_i32 + step_x, row_i32 + step_y);
                let mask_alpha = u8::try_from((center + neighbor) >> 1).unwrap_or(u8::MAX);
                if let Some(slot) = pixels.get_mut(row * width + column) {
                    let red = scale_by_alpha(slot.red(), mask_alpha);
                    let green = scale_by_alpha(slot.green(), mask_alpha);
                    let blue = scale_by_alpha(slot.blue(), mask_alpha);
                    let alpha = scale_by_alpha(slot.alpha(), mask_alpha);
                    if let Some(updated) = PremultipliedColorU8::from_rgba(red, green, blue, alpha)
                    {
                        *slot = updated;
                    }
                }
            }
        }
    }
}

/// Precache an `htmlText` field (`TextField.UpdateGraphics`), returning
/// its bitmap (when non-empty), its unrounded graphics bounds and any
/// placed stickers.
pub(crate) fn precache_html(font: &mut Font, field: &HtmlField<'_>) -> Option<HtmlPrecached> {
    let size = field.size.to_f32()?;
    let spacing = field.letter_spacing.to_f32()?;
    let parts = parse_html(field.html);
    let has_filter = !parts.is_empty() && !field.shadows.is_empty();
    let mut outline = 0.0;
    if has_filter {
        for shadow in field.shadows {
            outline += shadow.extension();
        }
    }
    let line_height = field.size * LINE_HEIGHT_MULTIPLIER;
    let mut cursor_x = 0.0_f64;
    let mut cursor_y = 0.0_f64;
    let mut old_line = 0_usize;
    let mut bounds = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    let mut spans = Vec::new();
    let mut stickers = Vec::new();
    for part in parts {
        match part {
            HtmlPart::Sticker(frame) => {
                if field.align == Align::Left
                    && let Some(width) = STICKER_WIDTHS.get(frame.saturating_sub(1))
                {
                    stickers.push(PlacedSticker {
                        frame,
                        horizontal: cursor_x,
                        vertical_center: cursor_y - line_height / 2.0,
                    });
                    cursor_x += *width / field.scale / 4.0;
                }
            }
            HtmlPart::Text { line, text, color } => {
                if line > old_line {
                    let delta = (line - old_line).to_f64()?;
                    cursor_y += line_height * delta;
                    cursor_x = 0.0;
                    old_line = line;
                }
                let measured = font.measure(&text, (size, spacing));
                let width = f64::from(measured.width);
                let align_shift = match field.align {
                    Align::Left => 0.0,
                    Align::Center => width / 2.0,
                    Align::Right => width,
                };
                if let Some((ink_left, ink_top, ink_right, ink_bottom)) = measured.ink {
                    let box_left = -f64::from(ink_left) + align_shift;
                    let box_right = f64::from(ink_right) - align_shift;
                    let ascent = -f64::from(ink_top);
                    let descent = f64::from(ink_bottom);
                    bounds.0 = bounds.0.min(cursor_x - box_left);
                    bounds.1 = bounds.1.min(cursor_y - ascent);
                    bounds.2 = bounds.2.max(cursor_x + box_right);
                    bounds.3 = bounds.3.max(cursor_y + descent);
                }
                let origin_x = match field.align {
                    Align::Left => cursor_x,
                    Align::Center => cursor_x - width / 2.0,
                    Align::Right => cursor_x - width,
                };
                spans.push((text, origin_x, cursor_y, color.unwrap_or(field.color)));
                cursor_x += width;
            }
        }
    }
    #[expect(clippy::float_cmp, reason = "The page compares exactly")]
    let is_point = bounds.0 == bounds.2 && bounds.1 == bounds.3;
    if is_point {
        return Some(HtmlPrecached {
            canvas: None,
            bounds,
            stickers,
        });
    }
    let (left, top, right, bottom) = (
        bounds.0.floor(),
        bounds.1.floor(),
        bounds.2.ceil(),
        bounds.3.ceil(),
    );
    let canvas_width = (right - left + outline * 2.0).max(1.0).trunc().to_usize()?;
    let canvas_height = (bottom - top + outline * 2.0).max(1.0).trunc().to_usize()?;
    let translate = ((-left + outline).to_f32()?, (-top + outline).to_f32()?);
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
    let base_x = translate.0 + left_margin.to_f32()?;
    let base_y = translate.1 + top_margin.to_f32()?;
    for (text, origin_x, origin_y, color) in &spans {
        font.fill_text(
            &mut layer,
            (text, size, spacing),
            ((base_x, base_y), (origin_x.to_f32()?, origin_y.to_f32()?)),
            *color,
        );
    }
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
    if field.custom_antialias {
        apply_flash_antialias(&mut canvas);
    }
    Some(HtmlPrecached {
        canvas: Some((canvas, (left - outline, top - outline))),
        bounds,
        stickers,
    })
}
