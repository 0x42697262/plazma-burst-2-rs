//! Text as the page's canvas draws it with its web fonts (`assets/fonts`,
//! which its `@font-face` rules load): shaped ([`shaping`]), measured as
//! `measureText` measures it (the width, and the ink box of the glyphs'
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
pub(crate) mod shaping;
pub(crate) mod substitution;

use crate::desktop::game::display::text::glyphs::{GlyphMask, glyph_bounds, glyph_mask, hinting};
use crate::desktop::game::display::text::shadow::Layer;
use crate::desktop::game::display::text::shaping::{Shaped, position_to_float, shape};
use num_traits::ToPrimitive;
use skrifa::FontRef;
use skrifa::outline::HintingInstance;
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

/// `gfx::RectF::Union`: an empty rectangle is left out.
fn union(kept: Option<Bounds>, added: Bounds) -> Option<Bounds> {
    let is_empty = added.0 >= added.2 || added.1 >= added.3;
    if is_empty {
        return kept;
    }
    Some(match kept {
        None => added,
        Some(found) => (
            found.0.min(added.0),
            found.1.min(added.1),
            found.2.max(added.2),
            found.3.max(added.3),
        ),
    })
}

/// A loaded web font and the glyphs drawn from it.
pub(crate) struct Font {
    /// The font file.
    data: Vec<u8>,
    /// The hinting instance of each size (by its bits).
    instances: BTreeMap<u32, Option<HintingInstance>>,
    /// The mask of each glyph at each size (by the size's bits).
    masks: BTreeMap<(u32, u32), Option<GlyphMask>>,
}

impl std::fmt::Debug for Font {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Font")
    }
}

impl Font {
    /// The font of the file's bytes, `None` where it does not parse.
    pub(crate) fn from_bytes(data: Vec<u8>) -> Option<Self> {
        FontRef::new(&data).ok()?;
        Some(Self {
            data,
            instances: BTreeMap::new(),
            masks: BTreeMap::new(),
        })
    }

    /// The font's tables.
    fn reference(&self) -> Option<FontRef<'_>> {
        FontRef::new(&self.data).ok()
    }

    /// The shaping of `text` at `size` pixels with `letter_spacing`
    /// pixels of letter spacing.
    pub(crate) fn shape(&mut self, text: &str, (size, letter_spacing): (f32, f32)) -> Shaped {
        self.ensure_instance(size);
        let instance = self.instances.get(&size.to_bits()).and_then(Option::as_ref);
        FontRef::new(&self.data)
            .ok()
            .map(|font| shape(&font, (text, size, letter_spacing), instance))
            .unwrap_or_default()
    }

    /// Make the hinting instance of `size` once.
    fn ensure_instance(&mut self, size: f32) {
        if self.instances.contains_key(&size.to_bits()) {
            return;
        }
        let instance = self.reference().and_then(|font| hinting(&font, size));
        self.instances.insert(size.to_bits(), instance);
    }

    /// The mask rectangle of `glyph` at `size`, `(left, top, right,
    /// bottom)`, `None` without ink.
    fn rectangle(&mut self, glyph: u32, size: f32) -> Option<(i32, i32, i32, i32)> {
        self.ensure_instance(size);
        let font = FontRef::new(&self.data).ok()?;
        let instance = self.instances.get(&size.to_bits())?.as_ref()?;
        glyph_bounds(&font, glyph, instance)
    }

    /// The mask of `glyph` at `size`, made once.
    fn mask(&mut self, glyph: u32, size: f32) -> Option<GlyphMask> {
        let key = (glyph, size.to_bits());
        if let Some(found) = self.masks.get(&key) {
            return found.clone();
        }
        self.ensure_instance(size);
        let made = FontRef::new(&self.data).ok().and_then(|font| {
            let instance = self.instances.get(&size.to_bits())?.as_ref()?;
            glyph_mask(&font, glyph, instance)
        });
        self.masks.insert(key, made.clone());
        made
    }

    /// `measureText` of `text` at `size` with `letter_spacing`: each
    /// word's ink is the union of its glyphs' rectangles each moved by the
    /// advances before it, the words' inks moved by the widths before them
    /// (`MeasureRuns`).
    pub(crate) fn measure(&mut self, text: &str, (size, letter_spacing): (f32, f32)) -> Measured {
        let shaped = self.shape(text, (size, letter_spacing));
        let mut ink = None;
        let mut start = 0.0_f32;
        for word in &shaped.words {
            let mut word_ink = None;
            let mut origin = 0_i64;
            for glyph in word {
                if let Some((left, top, right, bottom)) = self.rectangle(glyph.glyph, size) {
                    let shift = position_of(origin);
                    word_ink = union(
                        word_ink,
                        (
                            left.to_f32().unwrap_or_default() + shift,
                            top.to_f32().unwrap_or_default(),
                            right.to_f32().unwrap_or_default() + shift,
                            bottom.to_f32().unwrap_or_default(),
                        ),
                    );
                }
                origin += i64::from(glyph.advance);
            }
            if let Some((left, top, right, bottom)) = word_ink {
                ink = union(ink, (left + start, top, right + start, bottom));
            }
            start += Shaped::word_width(word);
        }
        Measured {
            width: shaped.width(),
            ink,
        }
    }

    /// `fillText(text, x, y)` at `size` with `letter_spacing` in `color` onto
    /// `layer`, the text's origin at `origin` once the context's
    /// translation `translate` is added: each word drawn after the widths
    /// before it, each glyph's mask at `floor(position + 0.5)`.
    pub(crate) fn fill_text(
        &mut self,
        layer: &mut Layer,
        (text, size, letter_spacing): (&str, f32, f32),
        (translate, origin): ((f32, f32), (f32, f32)),
        color: [u8; 4],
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
            for glyph in word {
                let place = ((advance + base.0).floor().to_i64(), base.1.floor().to_i64());
                if let (Some(mask), (Some(column), Some(row))) =
                    (self.mask(glyph.glyph, size), place)
                {
                    blit_mask(layer, &mask, (column, row), (color, &table));
                }
                advance += position_to_float(glyph.advance);
            }
            point.0 += Shaped::word_width(word);
        }
    }
}

/// A 16.16 position as a float.
fn position_of(position: i64) -> f32 {
    position.to_f32().unwrap_or_default() / 65_536.0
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
fn blend_mask_pixel(color: [u8; 4], coverage: u8, under: [u8; 4]) -> [u8; 4] {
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
