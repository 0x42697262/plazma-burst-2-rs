//! Text as the page's canvas draws it with its web fonts (`assets/fonts`,
//! which its `@font-face` rules load): shaped and measured by `pb2_text`
//! as `measureText` measures it (the width, and the ink box of the glyphs'
//! mask rectangles), drawn by `fillText` (each glyph's mask
//! ([`glyphs`]) at its position rounded to a whole pixel, the pinned
//! browser's text being without subpixel positioning, through the
//! pre-blend table of the fill color ([`gamma`]), blended in the fill
//! color by the legacy blitter of its kind, black, opaque or not), through the canvas's `filter`
//! where it is a chain of drop shadows ([`shadow`]); and the page's text
//! field, a precached graphics of one `writeText` ([`field`]).
pub(crate) mod field;
pub(crate) mod gamma;
pub(crate) mod glyphs;
pub(crate) mod shadow;

use crate::desktop::game::display::text::glyphs::{GlyphMask, bold_glyph_mask, glyph_mask};
use crate::desktop::game::display::text::shadow::Layer;
use num_traits::ToPrimitive;
use pb2_text::shaping::{Shaped, position_to_float};
use std::collections::BTreeMap;

/// A rectangle `(left, top, right, bottom)` in single precision.
pub(crate) type Bounds = (f32, f32, f32, f32);

/// What `measureText` gives: the width and the ink box of the glyphs,
/// `None` where no glyph has ink.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Measured {
    /// `width`.
    pub(crate) width: f32,
    /// The union of the glyphs' mask rectangles, relative to the text's
    /// origin.
    pub(crate) ink: Option<Bounds>,
}

/// A loaded web font, shaped and measured by `pb2_text`, and the masks of
/// the glyphs drawn from it.
#[derive(Debug)]
pub(crate) struct Font {
    /// The font, its shaping and its outlines.
    shaper: pb2_text::Font,
    /// The mask of each glyph of each face at each size (by the size's
    /// bits).
    masks: BTreeMap<(usize, u32, u32), Option<GlyphMask>>,
    /// Synthetic-bold masks keyed by `(face, glyph, size.to_bits())`.
    bold_masks: BTreeMap<(usize, u32, u32), Option<GlyphMask>>,
}

impl Font {
    /// The font of the file's bytes, `None` where it does not parse.
    pub(crate) fn from_bytes(data: Vec<u8>) -> Option<Self> {
        Some(Self {
            shaper: pb2_text::Font::from_bytes(data)?,
            masks: BTreeMap::new(),
            bold_masks: BTreeMap::new(),
        })
    }

    /// The shaping of `text` at `size` pixels with `letter_spacing`
    /// pixels of letter spacing ([`pb2_text::Font::shape`]).
    pub(crate) fn shape(&mut self, text: &str, (size, letter_spacing): (f32, f32)) -> Shaped {
        self.shaper.shape(text, size, letter_spacing)
    }

    /// The mask of `glyph` of face `face` at `size`, made once.
    fn mask(&mut self, (face, glyph): (usize, u32), size: f32) -> Option<GlyphMask> {
        let key = (face, glyph, size.to_bits());
        if let Some(found) = self.masks.get(&key) {
            return found.clone();
        }
        let made = self
            .shaper
            .outline((face, glyph), size)
            .and_then(|verbs| glyph_mask(&verbs));
        self.masks.insert(key, made.clone());
        made
    }

    /// The synthetic-bold mask of `glyph` of face `face` at `size`, made once.
    fn bold_mask(&mut self, (face, glyph): (usize, u32), size: f32) -> Option<GlyphMask> {
        let key = (face, glyph, size.to_bits());
        if let Some(found) = self.bold_masks.get(&key) {
            return found.clone();
        }
        let made = self
            .shaper
            .outline((face, glyph), size)
            .and_then(|verbs| bold_glyph_mask(&verbs, size));
        self.bold_masks.insert(key, made.clone());
        made
    }

    /// `measureText` of `text` at `size` with `letter_spacing`
    /// ([`pb2_text::Font::measure_spaced`]): its width, and its ink box,
    /// `None` where it is empty.
    pub(crate) fn measure(&mut self, text: &str, (size, letter_spacing): (f32, f32)) -> Measured {
        let measured = self.shaper.measure_spaced(text, size, letter_spacing);
        let ink = measured.ink;
        let bounds = if ink.is_empty() {
            None
        } else {
            Some((ink.x(), ink.y(), ink.right(), ink.bottom()))
        };
        Measured {
            width: measured.width,
            ink: bounds,
        }
    }

    /// `measureText` with synthetic-bold glyph masks.
    pub(crate) fn measure_bold(
        &mut self,
        text: &str,
        (size, letter_spacing): (f32, f32),
    ) -> Measured {
        let shaped = self.shape(text, (size, letter_spacing));
        let mut cursor = 0.0_f32;
        let mut ink: Option<Bounds> = None;
        for word in &shaped.words {
            let mut advance = 0.0_f32;
            for glyph in word.runs.iter().flatten() {
                let offset = (
                    position_to_float(glyph.horizontal_offset),
                    -position_to_float(glyph.vertical_offset),
                );
                if let Some(mask) = self.bold_mask((glyph.face, glyph.glyph), size) {
                    let gx = cursor + advance + offset.0 + mask.corner.0.to_f32().unwrap_or(0.0);
                    let gy = offset.1 + mask.corner.1.to_f32().unwrap_or(0.0);
                    let gr = gx + mask.size.0.to_f32().unwrap_or(0.0);
                    let gb = gy + mask.size.1.to_f32().unwrap_or(0.0);
                    ink = Some(match ink {
                        Some((left, top, right, bottom)) => {
                            (left.min(gx), top.min(gy), right.max(gr), bottom.max(gb))
                        }
                        None => (gx, gy, gr, gb),
                    });
                }
                advance += position_to_float(glyph.advance);
            }
            cursor += word.width();
        }
        Measured { width: cursor, ink }
    }

    /// `fillText(text, x, y)` at `size` with `letter_spacing` in `color` onto
    /// `layer`, the text's origin at `origin` once the context's
    /// translation `translate` is added: each item drawn after the widths
    /// before it, its runs' glyphs one after another, each glyph's mask at
    /// `floor(position + 0.5)`.
    pub(crate) fn fill_text(
        &mut self,
        layer: &mut Layer,
        (text, size, letter_spacing): (&str, f32, f32),
        (translate, origin): ((f32, f32), (f32, f32)),
        color: [u8; 4],
    ) {
        self.fill_text_styled(
            layer,
            (text, size, letter_spacing),
            (translate, origin),
            color,
            false,
        );
    }

    /// `fillText` with optional synthetic bold (`bold = true`).
    pub(crate) fn fill_text_styled(
        &mut self,
        layer: &mut Layer,
        (text, size, letter_spacing): (&str, f32, f32),
        (translate, origin): ((f32, f32), (f32, f32)),
        color: [u8; 4],
        bold: bool,
    ) {
        let [red, green, blue, alpha] = color;
        if alpha == 0 {
            return;
        }
        let shaped = self.shape(text, (size, letter_spacing));
        let table = crate::desktop::game::display::text::gamma::table_for([red, green, blue]);
        let mut point = origin;
        for word in &shaped.words {
            let base = (translate.0 + point.0 + 0.5, translate.1 + point.1 + 0.5);
            let mut advance = 0.0_f32;
            for glyph in word.runs.iter().flatten() {
                let offset = (
                    position_to_float(glyph.horizontal_offset),
                    -position_to_float(glyph.vertical_offset),
                );
                let place = (
                    (advance + offset.0 + base.0).floor().to_i64(),
                    (offset.1 + base.1).floor().to_i64(),
                );
                let mask = if bold {
                    self.bold_mask((glyph.face, glyph.glyph), size)
                } else {
                    self.mask((glyph.face, glyph.glyph), size)
                };
                if let (Some(mask), (Some(column), Some(row))) = (mask, place) {
                    blit_mask(layer, &mask, (column, row), (color, &table));
                }
                advance += position_to_float(glyph.advance);
            }
            point.0 += word.width();
        }
    }
}

/// `approx_scale`: `(a·b + a) >> 8`.
fn approximate_scale(value: u8, by: u8) -> u8 {
    let scaled = (u32::from(value) * u32::from(by) + u32::from(value)) >> 8;
    u8::try_from(scaled).unwrap_or(u8::MAX)
}

/// `SkMulDiv255Round`.
fn multiply_divide_255(first: u8, second: u8) -> u8 {
    let product = u32::from(first) * u32::from(second) + 128;
    u8::try_from((product + (product >> 8)) >> 8).unwrap_or(u8::MAX)
}

/// `blit_mask_d32_a8` of one pixel `under` at coverage `coverage` in
/// `color` (red, green, blue and alpha, not premultiplied): black takes
/// `blit_mask_d32_a8_black` (the alpha `aa`, plus the pixel times
/// `255 - aa`), an opaque color `_opaque` (`s·aa + d·(255 - aa)`), any
/// other `_general` (the premultiplied color times `aa`, plus the pixel
/// times 255 less that alpha), each product `approx_scale`.
pub(crate) fn blend_mask_pixel(color: [u8; 4], coverage: u8, under: [u8; 4]) -> [u8; 4] {
    let [red, green, blue, alpha] = color;
    let mut blended = [0_u8; 4];
    if color == [0, 0, 0, u8::MAX] {
        for (slot, bottom) in blended.iter_mut().zip(under) {
            *slot = approximate_scale(bottom, u8::MAX - coverage);
        }
        blended[3] = blended[3].wrapping_add(coverage);
        return blended;
    }
    if alpha == u8::MAX {
        for (slot, (top, bottom)) in blended
            .iter_mut()
            .zip([red, green, blue, alpha].iter().zip(under))
        {
            *slot = approximate_scale(*top, coverage)
                .wrapping_add(approximate_scale(bottom, u8::MAX - coverage));
        }
        return blended;
    }
    let premultiplied = [
        multiply_divide_255(red, alpha),
        multiply_divide_255(green, alpha),
        multiply_divide_255(blue, alpha),
        alpha,
    ];
    let left = premultiplied.map(|channel| approximate_scale(channel, coverage));
    let keep = u8::MAX - left[3];
    for (slot, (top, bottom)) in blended.iter_mut().zip(left.iter().zip(under)) {
        *slot = top.wrapping_add(approximate_scale(bottom, keep));
    }
    blended
}

/// `blit_mask_d32_a8` of `mask` through the pre-blend `table` with its
/// corner moved to `place` in `color` ([`blend_mask_pixel`]).
fn blit_mask(
    layer: &mut Layer,
    mask: &GlyphMask,
    place: (i64, i64),
    (color, table): ([u8; 4], &[u8; 256]),
) {
    let (left, top) = (
        place.0 + i64::from(mask.corner.0),
        place.1 + i64::from(mask.corner.1),
    );
    let width = usize::try_from(mask.size.0).unwrap_or(0);
    for (index, coverage) in mask.alphas.iter().enumerate() {
        if *coverage == 0 || width == 0 {
            continue;
        }
        let (Some(column), Some(row)) = (
            (index % width).to_i64().map(|offset| left + offset),
            (index / width).to_i64().map(|offset| top + offset),
        ) else {
            continue;
        };
        let (Ok(column), Ok(row)) = (usize::try_from(column), usize::try_from(row)) else {
            continue;
        };
        if column >= layer.width || row >= layer.height {
            continue;
        }
        let Some(pixel) = layer.pixels.get_mut(row * layer.width + column) else {
            continue;
        };
        let alpha = table
            .get(usize::from(*coverage))
            .copied()
            .unwrap_or(*coverage);
        if alpha == 0 {
            continue;
        }
        *pixel = blend_mask_pixel(color, alpha, *pixel);
    }
}

#[cfg(test)]
mod tests;
