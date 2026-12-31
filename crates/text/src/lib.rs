//! Text shaped and measured as the page's canvas shapes and measures it
//! with its web fonts (`assets/fonts`, which the page's `@font-face` rules
//! load), in the pinned browser: the text cut into words of one direction
//! in visual order ([`prepare`]: its spaces normalized, its bidirectional
//! runs), each shaped ([`shaping`], its script runs ([`script`]), its
//! glyphs substituted first ([`substitution`]) over the glyphs a lookup
//! skips ([`layout`]), an Arabic run's letters joined ([`arabic`]), its
//! default ignorables hidden), its width the shaped
//! advances, and its ink box the union of its glyphs' hinted bounds
//! ([`outline`]) each moved by the advances before it, as `measureText`
//! gives them; and the bounds the page's graphics widen by a `writeText`
//! of it. A character the web font lacks is shaped in the system font
//! the browser falls back to, embedded from `assets/fallback-fonts`
//! ([`shaping`]). The desktop app draws its text from this shaping.
//!
//! The skrifa and read-fonts versions are pinned to the ones the pinned
//! browser vendors.
//!
//! # Incomplete
//! Only the alphabetic baseline of a left to right canvas is measured,
//! and glyphs without offsets; at 4 pixels or less the browser would take
//! precise glyph bounds only with its experimental feature
//! `CanvasTextMetricsPreciseBounds`, off in the pinned build, so the ink
//! bounds of the runs are used at every size.
mod arabic;
mod layout;
mod mirroring;
pub mod outline;
mod positioning;
mod prepare;
pub mod rect;
mod script;
pub mod shaping;
mod substitution;
mod unicode;

use crate::outline::{Verb, glyph_bounds, hinting, path};
use crate::rect::{GlyphBoundsAccumulator, RectF, VectorizedGlyphBoundsAccumulator};
use crate::shaping::{Shaped, ShapedWord, shape};
use num_traits::ToPrimitive;
use pb2_js_number::{js_max, js_min};
use skrifa::FontRef;
use skrifa::outline::HintingInstance;
use std::collections::BTreeMap;

/// What `measureText` gives of a text: its width and the ink box of its
/// glyphs relative to its origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measured {
    /// `width`.
    pub width: f32,
    /// The union of the glyphs' rectangles (`glyph_bounds`).
    pub ink: RectF,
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

/// `baseline_y` of the canvas's default `textBaseline`, `alphabetic`.
const ALPHABETIC_BASELINE: f32 = 0.0;

/// A 16.16 position as a float.
fn position_of(position: i64) -> f32 {
    position.to_f32().unwrap_or_default() / 65_536.0
}

/// One font file and its hinting instance at each size.
struct Face {
    /// The font file.
    data: Vec<u8>,
    /// The hinting instance of each size (by its bits).
    instances: BTreeMap<u32, Option<HintingInstance>>,
}

impl std::fmt::Debug for Face {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Face")
    }
}

impl Face {
    /// The face of the file's bytes, `None` where it does not parse.
    fn from_bytes(data: Vec<u8>) -> Option<Self> {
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
}

/// The system fonts the pinned browser falls back to for a character the
/// web font lacks, in the order its fontconfig sort gives them
/// (`gfx::GetFallbackFontForChar`: the first font of the sort for the
/// locale `en-US` whose character set holds the character; see
/// `assets/fallback-fonts/README.md`).
const FALLBACK_FONTS: [&[u8]; 2] = [
    include_bytes!("../../../assets/fallback-fonts/NotoSansHebrew-Regular.ttf"),
    include_bytes!("../../../assets/fallback-fonts/NotoNastaliqUrdu-Regular.ttf"),
];

/// A web font and the fallback fonts after it: face 0 is the web font,
/// face `n` the `n`th of [`FALLBACK_FONTS`].
pub struct Font {
    /// Each face.
    faces: Vec<Face>,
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
        let mut faces = vec![Face::from_bytes(data)?];
        for fallback in FALLBACK_FONTS {
            faces.push(Face::from_bytes(fallback.to_vec())?);
        }
        Some(Self { faces })
    }

    /// The shaping of `text` at `size` pixels with `letter_spacing`
    /// pixels of letter spacing, the characters the web font lacks in the
    /// fallback fonts.
    pub fn shape(&mut self, text: &str, size: f32, letter_spacing: f32) -> Shaped {
        for face in &mut self.faces {
            face.ensure_instance(size);
        }
        let mut fonts = Vec::new();
        for face in &self.faces {
            let Ok(font) = FontRef::new(&face.data) else {
                return Shaped::default();
            };
            let instance = face.instances.get(&size.to_bits()).and_then(Option::as_ref);
            fonts.push((font, instance));
        }
        shape(&fonts, (text, size, letter_spacing))
    }

    /// The hinted outline of `glyph` of face `face` at `size`, its verbs
    /// in pixels with `y` downwards; `None` where the font has none.
    pub fn outline(&mut self, (face, glyph): (usize, u32), size: f32) -> Option<Vec<Verb>> {
        let found = self.faces.get_mut(face)?;
        found.ensure_instance(size);
        let font = FontRef::new(&found.data).ok()?;
        let instance = found.instances.get(&size.to_bits())?.as_ref()?;
        path(&font, glyph, instance)
    }

    /// The rectangle of `glyph` of face `face` at `size`, its mask's
    /// bounds as Skia's `getBounds` gives them (`SkRectToRectF`); `None`
    /// without ink.
    fn rectangle(&mut self, (face, glyph): (usize, u32), size: f32) -> Option<RectF> {
        let found = self.faces.get_mut(face)?;
        found.ensure_instance(size);
        let font = FontRef::new(&found.data).ok()?;
        let instance = found.instances.get(&size.to_bits())?.as_ref()?;
        let (left, top, right, bottom) = glyph_bounds(&font, glyph, instance)?;
        Some(RectF::from_sides(
            left.to_f32()?,
            top.to_f32()?,
            right.to_f32()?,
            bottom.to_f32()?,
        ))
    }

    /// `TextMetrics::MeasureRuns` of `text` at `size`: each item (one
    /// shape result) has the ink bounds of its glyphs
    /// ([`Font::item_ink`]), moved by the widths before it and united into
    /// the text's (`gfx::RectF::Union`); the width is the items' widths
    /// added.
    #[must_use]
    pub fn measure(&mut self, text: &str, size: f32) -> Measured {
        self.measure_spaced(text, size, 0.0)
    }

    /// [`Font::measure`] of `text` with `letter_spacing` pixels of letter
    /// spacing.
    #[must_use]
    pub fn measure_spaced(&mut self, text: &str, size: f32, letter_spacing: f32) -> Measured {
        let shaped = self.shape(text, size, letter_spacing);
        let mut glyph_bounds = RectF::default();
        let mut start = 0.0_f32;
        for word in &shaped.words {
            let mut ink_bounds = self.item_ink(word, size, letter_spacing);
            ink_bounds.offset(start, 0.0);
            glyph_bounds.union(ink_bounds);
            start += word.width();
        }
        Measured {
            width: start,
            ink: glyph_bounds,
        }
    }

    /// `ShapeResult::ComputeInkBounds` of an item: each run's glyphs'
    /// rectangles at their origins, from the run's start rounded up
    /// (`InlineLayoutUnit::FromFloatCeil`), accumulated by
    /// [`GlyphBoundsAccumulator`], or by
    /// [`VectorizedGlyphBoundsAccumulator`] for a run of 16 glyphs or
    /// more, and united; with letter spacing, an item
    /// of a negative width has its bounds widened left to cover it
    /// (`PlainTextNode::Shape`).
    fn item_ink(&mut self, word: &ShapedWord, size: f32, letter_spacing: f32) -> RectF {
        let mut ink_bounds = RectF::default();
        let mut run_advance = 0.0_f32;
        for run in &word.runs {
            let mut accumulated = GlyphBoundsAccumulator::default();
            let mut origin = (f64::from(run_advance) * 65_536.0)
                .ceil()
                .to_i64()
                .unwrap_or_default();
            let mut placed = Vec::with_capacity(run.len());
            for glyph in run {
                let rectangle = self
                    .rectangle((glyph.face, glyph.glyph), size)
                    .unwrap_or_default();
                let offset = (
                    crate::shaping::position_to_float(glyph.horizontal_offset),
                    -crate::shaping::position_to_float(glyph.vertical_offset),
                );
                placed.push((rectangle, position_of(origin), offset));
                origin += i64::from(glyph.advance);
            }
            if run.len() >= VectorizedGlyphBoundsAccumulator::THRESHOLD {
                let mut vectorized = VectorizedGlyphBoundsAccumulator::default();
                let mut blocks = placed.chunks_exact(VectorizedGlyphBoundsAccumulator::STRIDE);
                for block in &mut blocks {
                    if let [first, second, third, fourth] = block {
                        vectorized.unite4([*first, *second, *third, *fourth]);
                    }
                }
                for (rectangle, at, offset) in blocks.remainder() {
                    vectorized.unite1(*rectangle, *at, *offset);
                }
                ink_bounds.union(vectorized.build_bounds());
            } else {
                for (rectangle, at, offset) in placed {
                    accumulated.unite(rectangle, at, offset);
                }
                ink_bounds.union(accumulated.build_bounds());
            }
            run_advance += ShapedWord::run_width(run);
        }
        let width = word.width();
        let has_spacing = letter_spacing != 0.0;
        if has_spacing && width < 0.0 {
            let left = width.min(ink_bounds.right() - ink_bounds.x());
            if left < ink_bounds.x() {
                ink_bounds.outset_left(ink_bounds.x() - left);
            }
        }
        ink_bounds
    }

    /// The `actualBoundingBox` fields of `measureText` of `text` at `size`
    /// aligned by `align` (`TextMetrics::Update`, alphabetic baseline):
    /// the anchor `text_align_dx` is 0, half the width or the width, kept
    /// in single precision, and each field is computed in single precision
    /// from the glyph bounds.
    #[must_use]
    pub fn ink_box(&mut self, text: &str, size: f32, align: Align) -> InkBox {
        let measured = self.measure(text, size);
        let real_width = f64::from(measured.width);
        let anchor = match align {
            Align::Left => 0.0_f32,
            Align::Center => (real_width / 2.0).to_f32().unwrap_or_default(),
            Align::Right => real_width.to_f32().unwrap_or_default(),
        };
        let bounds = measured.ink;
        InkBox {
            left: f64::from(-bounds.x() + anchor),
            right: f64::from(bounds.right() - anchor),
            ascent: f64::from(-bounds.y() - ALPHABETIC_BASELINE),
            descent: f64::from(bounds.bottom() + ALPHABETIC_BASELINE),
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
