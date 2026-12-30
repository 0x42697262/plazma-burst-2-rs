//! Text measured as the page's canvas measures it with its web fonts
//! (`assets/fonts`, which the page's `@font-face` rules load), in the
//! pinned browser: the text shaped ([`shaping`], its glyphs substituted
//! first, [`substitution`]), its width the shaped advances, and its ink box
//! the union of its glyphs' hinted bounds ([`outline`]) each moved by the
//! advances before it, as `measureText` gives them; and the bounds the
//! page's graphics widen by a `writeText` of it.
//!
//! The skrifa and read-fonts versions are pinned to the ones the pinned
//! browser vendors.
mod outline;
mod shaping;
mod substitution;

use crate::outline::{glyph_bounds, hinting};
use crate::shaping::{Shaped, shape};
use num_traits::ToPrimitive;
use pb2_js_number::{js_max, js_min};
use skrifa::FontRef;
use skrifa::outline::HintingInstance;
use std::collections::BTreeMap;

/// A rectangle `(left, top, right, bottom)` in single precision.
pub type Bounds = (f32, f32, f32, f32);

/// What `measureText` gives of a text: its width and the ink box of its
/// glyphs relative to its origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measured {
    /// `width`.
    pub width: f32,
    /// The union of the glyphs' rectangles.
    pub ink: Bounds,
}

/// `textAlign`, which moves the anchor the bounding box is measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// `left` (and `start` in a left to right text).
    Left,
    /// `center`.
    Center,
    /// `right` (and `end` in a left to right text).
    Right,
}

impl Align {
    /// The canvas's `textAlign` of the value given, `None` for a value
    /// the canvas ignores (it keeps the one before; a page's text field
    /// sets one it accepts).
    #[must_use]
    pub fn of(value: &str) -> Option<Self> {
        match value {
            "left" | "start" => Some(Self::Left),
            "center" => Some(Self::Center),
            "right" | "end" => Some(Self::Right),
            _ => None,
        }
    }
}

/// The `actualBoundingBox` fields of `measureText`: the ink box from the
/// alignment's anchor (the start, the middle or the end of the width).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InkBox {
    /// `actualBoundingBoxLeft`.
    pub left: f64,
    /// `actualBoundingBoxRight`.
    pub right: f64,
    /// `actualBoundingBoxAscent`.
    pub ascent: f64,
    /// `actualBoundingBoxDescent`.
    pub descent: f64,
}

/// `gfx::RectF::Union`: an empty rectangle kept is replaced by the one
/// added, even an empty one; an empty one added is left out.
fn union(kept: Bounds, added: Bounds) -> Bounds {
    let is_empty = |rectangle: Bounds| rectangle.0 >= rectangle.2 || rectangle.1 >= rectangle.3;
    if is_empty(kept) {
        return added;
    }
    if is_empty(added) {
        return kept;
    }
    (
        kept.0.min(added.0),
        kept.1.min(added.1),
        kept.2.max(added.2),
        kept.3.max(added.3),
    )
}

/// A 16.16 position as a float.
fn position_of(position: i64) -> f32 {
    position.to_f32().unwrap_or_default() / 65_536.0
}

/// A web font and its hinting instance at each size.
pub struct Font {
    /// The font file.
    data: Vec<u8>,
    /// The hinting instance of each size (by its bits).
    instances: BTreeMap<u32, Option<HintingInstance>>,
}

impl std::fmt::Debug for Font {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Font")
    }
}

impl Font {
    /// The font of the file's bytes, `None` where it does not parse.
    #[must_use]
    pub fn from_bytes(data: Vec<u8>) -> Option<Self> {
        FontRef::new(&data).ok()?;
        Some(Self {
            data,
            instances: BTreeMap::new(),
        })
    }

    /// Make the hinting instance of `size` once.
    fn ensure_instance(&mut self, size: f32) {
        if self.instances.contains_key(&size.to_bits()) {
            return;
        }
        let instance = FontRef::new(&self.data)
            .ok()
            .and_then(|font| hinting(&font, size));
        self.instances.insert(size.to_bits(), instance);
    }

    /// The shaping of `text` at `size` pixels.
    fn shape(&mut self, text: &str, size: f32) -> Shaped {
        self.ensure_instance(size);
        let instance = self.instances.get(&size.to_bits()).and_then(Option::as_ref);
        FontRef::new(&self.data)
            .ok()
            .map(|font| shape(&font, text, size, instance))
            .unwrap_or_default()
    }

    /// The rectangle of `glyph` at `size`, `None` without ink.
    fn rectangle(&mut self, glyph: u32, size: f32) -> Option<(i32, i32, i32, i32)> {
        self.ensure_instance(size);
        let font = FontRef::new(&self.data).ok()?;
        let instance = self.instances.get(&size.to_bits())?.as_ref()?;
        glyph_bounds(&font, glyph, instance)
    }

    /// `measureText` of `text` at `size`: each word's ink is the union of
    /// its glyphs' rectangles each moved by the advances before it (a
    /// glyph without ink the empty rectangle there), the words' inks moved
    /// by the widths before them (`MeasureRuns`), both from the empty
    /// rectangle at the origin.
    #[must_use]
    pub fn measure(&mut self, text: &str, size: f32) -> Measured {
        let shaped = self.shape(text, size);
        let mut ink: Bounds = (0.0, 0.0, 0.0, 0.0);
        let mut start = 0.0_f32;
        for word in &shaped.words {
            let mut word_ink: Bounds = (0.0, 0.0, 0.0, 0.0);
            let mut origin = 0_i64;
            for glyph in word {
                let shift = position_of(origin);
                let rectangle = match self.rectangle(glyph.glyph, size) {
                    Some((left, top, right, bottom)) => (
                        left.to_f32().unwrap_or_default() + shift,
                        top.to_f32().unwrap_or_default(),
                        right.to_f32().unwrap_or_default() + shift,
                        bottom.to_f32().unwrap_or_default(),
                    ),
                    None => (shift, 0.0, shift, 0.0),
                };
                word_ink = union(word_ink, rectangle);
                origin += i64::from(glyph.advance);
            }
            let (left, top, right, bottom) = word_ink;
            ink = union(ink, (left + start, top, right + start, bottom));
            start += Shaped::word_width(word);
        }
        Measured {
            width: shaped.width(),
            ink,
        }
    }

    /// The `actualBoundingBox` fields of `measureText` of `text` at `size`
    /// aligned by `align`: the ink box less the anchor.
    #[must_use]
    pub fn ink_box(&mut self, text: &str, size: f32, align: Align) -> InkBox {
        let measured = self.measure(text, size);
        let width = f64::from(measured.width);
        let anchor = match align {
            Align::Left => 0.0,
            Align::Center => width / 2.0,
            Align::Right => width,
        };
        let (left, top, right, bottom) = measured.ink;
        InkBox {
            left: -f64::from(left) + anchor,
            right: f64::from(right) - anchor,
            ascent: -f64::from(top),
            descent: f64::from(bottom),
        }
    }

    /// The bounds `(x1, y1, x2, y2)` a cleared graphics holds after the
    /// page's `writeText(text, font, align, x, y)` measured it with a
    /// canvas context: each side widened from `(0, 0, 0, 0)` by the ink
    /// box around `(x, y)`.
    #[must_use]
    pub fn written_bounds(
        &mut self,
        text: &str,
        size: f32,
        align: Align,
        (horizontal, vertical): (f64, f64),
    ) -> (f64, f64, f64, f64) {
        let found = self.ink_box(text, size, align);
        (
            js_min(0.0, horizontal - found.left),
            js_min(0.0, vertical - found.ascent),
            js_max(0.0, horizontal + found.right),
            js_max(0.0, vertical + found.descent),
        )
    }
}

/// The page's web fonts by their `font-family`, each as its file.
const WEB_FONTS: [(&str, &[u8]); 3] = [
    (
        "EuropeExt",
        include_bytes!("../../../assets/fonts/EuropeExtNonBold.otf"),
    ),
    (
        "DejaVuSansMono",
        include_bytes!("../../../assets/fonts/DejaVuSansMono.ttf"),
    ),
    ("Roboto", include_bytes!("../../../assets/fonts/Roboto.ttf")),
];

/// The page's web fonts, loaded as they are first named.
#[derive(Debug, Default)]
pub struct WebFonts {
    /// Each family loaded so far.
    loaded: BTreeMap<&'static str, Font>,
}

/// A canvas `font` of a size in pixels and one family, `"27px EuropeExt"`:
/// its size and family; `None` for a font of another form (a style or a
/// weight before the size, a unit other than `px`, a list of families).
#[must_use]
pub fn parse_font(font: &str) -> Option<(f32, &str)> {
    let (size, family) = font.split_once(' ')?;
    let pixels = size.strip_suffix("px")?.parse::<f32>().ok()?;
    if family.is_empty() || family.contains(' ') || family.contains(',') {
        return None;
    }
    Some((pixels, family))
}

impl WebFonts {
    /// The font of `family`, `None` for a family the page does not load
    /// (a system font).
    pub fn family(&mut self, family: &str) -> Option<&mut Font> {
        let (name, data) = WEB_FONTS.iter().find(|(name, _)| *name == family)?;
        if !self.loaded.contains_key(name) {
            let font = Font::from_bytes(data.to_vec())?;
            self.loaded.insert(name, font);
        }
        self.loaded.get_mut(name)
    }

    /// The bounds a cleared graphics holds after `writeText` of `text` in
    /// the canvas `font` aligned by `align` at `(0, 0)`, as the page's text
    /// field draws its plain text; `None` for a font this crate does not
    /// hold (not of the form of [`parse_font`], or a system font).
    pub fn field_bounds(
        &mut self,
        text: &str,
        font: &str,
        align: Align,
    ) -> Option<(f64, f64, f64, f64)> {
        let (size, family) = parse_font(font)?;
        let loaded = self.family(family)?;
        Some(loaded.written_bounds(text, size, align, (0.0, 0.0)))
    }
}
