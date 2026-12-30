//! The canvas's shaping of a text in a web font, as the pinned browser
//! shapes it: the text is cut into words at each space (`PlainTextNode`,
//! a space is a word of its own, so no kerning crosses it), each word's
//! characters mapped to glyphs by the font's character map, each glyph
//! given its advance as Skia's Fontations scaler gives it without linear
//! metrics (the font's advance at the size, or the advance the hinting
//! adjusted rounded, where it is not 0 and differs, `generateMetrics`),
//! rounded to a whole pixel (Blink's advances for a font without subpixel
//! positioning), in 16.16 fixed
//! point as `HarfBuzz` keeps positions, then the `kern` lookups of the
//! font's positioning table applied (pair adjustments, their values
//! scaled by `(size << 16) / unitsPerEm` and rounded as `HarfBuzz`'s
//! `em_mult`), and each position with a fraction rounded to whole pixels
//! (`RoundHarfBuzzBufferPositions`, the font having no subpixel
//! positioning).
//!
//! The glyphs are substituted first ([`substitution`]).
//!
//! # Incomplete
//! Only pair adjustments (`PairPos` formats 1 and 2) of the `kern`
//! feature are applied; a font whose `kern` feature holds other lookup
//! types is positioned without them.
//!
//! [`substitution`]: crate::desktop::game::display::text::substitution
use num_traits::ToPrimitive;
use skrifa::raw::TableProvider;
use skrifa::raw::tables::gpos::{PairPos, PositionSubtables};
use skrifa::raw::tables::layout::LangSys;
use skrifa::{FontRef, GlyphId, MetadataProvider, Tag};

/// One fixed point unit of `HarfBuzz`'s positions, `1 << 16`.
const POSITION_ONE: f32 = 65_536.0;

/// The tag of the kerning feature.
const KERN: Tag = Tag::new(b"kern");

/// The script tags tried for a Latin text, in `HarfBuzz`'s order.
const SCRIPTS: [Tag; 3] = crate::desktop::game::display::text::substitution::SCRIPTS;

/// The characters the canvas turns into spaces before shaping
/// (`IsNormalizedCanvasSpaceCharacter`): tab, line feed, form feed and
/// carriage return.
const CANVAS_SPACES: [char; 4] = ['\t', '\n', '\u{c}', '\r'];

/// One shaped glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShapedGlyph {
    /// The glyph.
    pub(crate) glyph: u32,
    /// Its advance in `HarfBuzz`'s 16.16 positions.
    pub(crate) advance: i32,
    /// The index in its word of the character it came from.
    pub(crate) cluster: usize,
}

/// The shaped words of a text, in order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Shaped {
    /// Each word's glyphs.
    pub(crate) words: Vec<Vec<ShapedGlyph>>,
}

impl Shaped {
    /// The advance of a word, its glyphs' advances summed in single
    /// precision (`ShapeResult::Width`).
    pub(crate) fn word_width(word: &[ShapedGlyph]) -> f32 {
        word.iter()
            .map(|glyph| position_to_float(glyph.advance))
            .sum()
    }

    /// The width of the whole text, each word's width added in turn.
    pub(crate) fn width(&self) -> f32 {
        self.words
            .iter()
            .fold(0.0, |total, word| total + Self::word_width(word))
    }
}

/// `HarfBuzzPositionToFloat`.
pub(crate) fn position_to_float(position: i32) -> f32 {
    position.to_f32().unwrap_or_default() / POSITION_ONE
}

/// `SkiaScalarToHarfBuzzPosition`: clamped to the integers.
fn float_to_position(value: f32) -> i32 {
    let scaled = value * POSITION_ONE;
    if scaled.is_nan() {
        return 0;
    }
    scaled
        .clamp(
            i32::MIN.to_f32().unwrap_or_default(),
            i32::MAX.to_f32().unwrap_or_default(),
        )
        .to_i32()
        .unwrap_or(i32::MAX)
}

/// `RoundHarfBuzzPosition`, as a font without subpixel positioning
/// rounds the shaped positions: a value with a fraction rounded to whole
/// pixels, halves away from zero.
fn round_position(position: i32) -> i32 {
    if position.trailing_zeros() >= 16 {
        return position;
    }
    let pixels = (position.to_f32().unwrap_or_default() / POSITION_ONE).round();
    pixels.to_i32().unwrap_or_default().wrapping_shl(16)
}

/// `character`, or a space for one the canvas turns into a space.
fn canvas_space(character: char) -> char {
    if CANVAS_SPACES.contains(&character) {
        ' '
    } else {
        character
    }
}

/// The words of `text` as the canvas cuts them (`NextWordEndIndex`): a
/// space alone, or a run up to the next space.
fn words(text: &str) -> Vec<Vec<char>> {
    let normalized: Vec<char> = text.chars().map(canvas_space).collect();
    let mut found = Vec::new();
    let mut current: Vec<char> = Vec::new();
    for character in normalized {
        if character == ' ' {
            if !current.is_empty() {
                found.push(std::mem::take(&mut current));
            }
            found.push(vec![' ']);
        } else {
            current.push(character);
        }
    }
    if !current.is_empty() {
        found.push(current);
    }
    found
}

/// The shaping of `text` in `font` at `size` pixels, hinted by
/// `instance`, with `letter_spacing` pixels of letter spacing.
pub(crate) fn shape(
    font: &FontRef<'_>,
    (text, size, letter_spacing): (&str, f32, f32),
    instance: Option<&skrifa::outline::HintingInstance>,
) -> Shaped {
    let charmap = font.charmap();
    let metrics = font.glyph_metrics(
        skrifa::prelude::Size::new(size),
        skrifa::prelude::LocationRef::default(),
    );
    let lookups = kern_lookups(font);
    let scale = font
        .head()
        .ok()
        .map(|head| head.units_per_em())
        .filter(|units| *units != 0)
        .map(|units| (i64::from(float_to_position(size)) << 16) / i64::from(units));
    let words = words(text)
        .into_iter()
        .map(|word| {
            let mapped: Vec<GlyphId> = word
                .iter()
                .map(|character| charmap.map(*character).unwrap_or(GlyphId::NOTDEF))
                .collect();
            let mut glyphs: Vec<ShapedGlyph> =
                crate::desktop::game::display::text::substitution::substitute(
                    font,
                    mapped,
                    letter_spacing != 0.0,
                )
                .into_iter()
                .map(|(glyph, cluster)| {
                    let linear = metrics.advance_width(glyph).unwrap_or_default();
                    let advance = scaler_advance(font, glyph, linear, instance);
                    ShapedGlyph {
                        glyph: glyph.to_u32(),
                        advance: float_to_position((advance + 0.5).floor()),
                        cluster,
                    }
                })
                .collect();
            if let Some(scale) = scale {
                for lookup in &lookups {
                    apply_pair_lookup(font, *lookup, &mut glyphs, scale);
                }
            }
            for glyph in &mut glyphs {
                glyph.advance = round_position(glyph.advance);
            }
            apply_letter_spacing(&mut glyphs, &word, letter_spacing);
            glyphs
        })
        .collect();
    Shaped { words }
}

/// `TextRunLayoutUnit(float)`: `value` in 65536ths of a pixel, the
/// fraction cut off, clamped to the 32-bit range, NaN as 0.
fn layout_unit(value: f32) -> i32 {
    let scaled = value * POSITION_ONE;
    if scaled.is_nan() {
        return 0;
    }
    scaled
        .clamp(
            i32::MIN.to_f32().unwrap_or_default(),
            i32::MAX.to_f32().unwrap_or_default(),
        )
        .trunc()
        .to_i32()
        .unwrap_or(i32::MAX)
}

/// `Character::TreatAsZeroWidthSpace`: form feed, carriage return, the
/// object replacement character, the zero width joiners and every
/// default ignorable code point (`DerivedCoreProperties`).
fn is_zero_width_space(character: char) -> bool {
    let code = u32::from(character);
    let is_default_ignorable = matches!(
        code,
        0x00AD
            | 0x034F
            | 0x061C
            | 0x115F..=0x1160
            | 0x17B4..=0x17B5
            | 0x180B..=0x180F
            | 0x200B..=0x200F
            | 0x202A..=0x202E
            | 0x2060..=0x206F
            | 0x3164
            | 0xFE00..=0xFE0F
            | 0xFEFF
            | 0xFFA0
            | 0xFFF0..=0xFFF8
            | 0x1BCA0..=0x1BCA3
            | 0x1D173..=0x1D17A
            | 0xE0000..=0xE0FFF
    );
    matches!(code, 0x000C | 0x000D | 0xFFFC) || is_default_ignorable
}

/// `ShapeResult::ApplySpacing` of `letter_spacing` pixels to a word's
/// `glyphs`: the last glyph of each cluster gets the spacing
/// (`ComputeSpacing`) unless the cluster's character is a zero width
/// space; nothing where the spacing is 0.
fn apply_letter_spacing(glyphs: &mut [ShapedGlyph], word: &[char], letter_spacing: f32) {
    let spacing = layout_unit(letter_spacing);
    if spacing == 0 {
        return;
    }
    let clusters: Vec<usize> = glyphs.iter().map(|glyph| glyph.cluster).collect();
    for (index, glyph) in glyphs.iter_mut().enumerate() {
        if clusters.get(index + 1) == Some(&glyph.cluster) {
            continue;
        }
        let Some(character) = word.get(glyph.cluster) else {
            continue;
        };
        if !is_zero_width_space(*character) {
            glyph.advance = glyph.advance.saturating_add(spacing);
        }
    }
}

/// `generateMetrics`' advance of `glyph` whose linear advance is
/// `linear`: the advance the hinted outline adjusts, rounded half away
/// from zero, where there is one, it is not 0 and it differs.
fn scaler_advance(
    font: &FontRef<'_>,
    glyph: GlyphId,
    linear: f32,
    instance: Option<&skrifa::outline::HintingInstance>,
) -> f32 {
    let adjusted = instance.and_then(|instance| {
        crate::desktop::game::display::text::glyphs::hinted_advance(font, glyph, instance)
    });
    let Some(adjusted) = adjusted else {
        return linear;
    };
    let hinted = adjusted.round();
    #[expect(clippy::float_cmp, reason = "Skia compares exactly")]
    let is_kept = hinted != linear && hinted != 0.0;
    if is_kept {
        hinted
    } else {
        linear
    }
}

/// The indices of the lookups of the `kern` feature of the first script
/// of [`SCRIPTS`] the font has, in its default language system, sorted
/// (`HarfBuzz` applies a stage's lookups in index order).
fn kern_lookups(font: &FontRef<'_>) -> Vec<u16> {
    let Ok(gpos) = font.gpos() else {
        return Vec::new();
    };
    let (Ok(scripts), Ok(features)) = (gpos.script_list(), gpos.feature_list()) else {
        return Vec::new();
    };
    let language: Option<LangSys<'_>> = SCRIPTS.iter().find_map(|tag| {
        let record = scripts
            .script_records()
            .iter()
            .find(|record| record.script_tag() == *tag)?;
        let script = record.script(scripts.offset_data()).ok()?;
        script.default_lang_sys()?.ok()
    });
    let Some(language) = language else {
        return Vec::new();
    };
    let mut lookups: Vec<u16> = Vec::new();
    for index in language.feature_indices() {
        let Some(record) = features.feature_records().get(usize::from(index.get())) else {
            continue;
        };
        if record.feature_tag() != KERN {
            continue;
        }
        let Ok(feature) = record.feature(features.offset_data()) else {
            continue;
        };
        lookups.extend(
            feature
                .lookup_list_indices()
                .iter()
                .map(skrifa::raw::types::BigEndian::get),
        );
    }
    lookups.sort_unstable();
    lookups.dedup();
    lookups
}

/// `em_mult`: a value of the font's units in 16.16 positions.
fn em_mult(value: i16, scale: i64) -> i32 {
    i32::try_from((i64::from(value) * scale + 32_768) >> 16).unwrap_or_default()
}

/// The pair adjustment lookup `index` applied to `glyphs` forward, as
/// `HarfBuzz` applies a lookup: at each glyph its subtables are tried in
/// order with the next glyph; one that matches moves past the second glyph
/// where it adjusts it.
fn apply_pair_lookup(font: &FontRef<'_>, index: u16, glyphs: &mut [ShapedGlyph], scale: i64) {
    let Ok(gpos) = font.gpos() else {
        return;
    };
    let Ok(lookups) = gpos.lookup_list() else {
        return;
    };
    let Ok(lookup) = lookups.lookups().get(usize::from(index)) else {
        return;
    };
    let Ok(PositionSubtables::Pair(subtables)) = lookup.subtables() else {
        return;
    };
    let mut at = 0;
    while at + 1 < glyphs.len() {
        let (Some(first), Some(second)) = (glyphs.get(at), glyphs.get(at + 1)) else {
            break;
        };
        let (first_glyph, second_glyph) = (GlyphId::new(first.glyph), GlyphId::new(second.glyph));
        let mut applied = None;
        for subtable in subtables.iter() {
            let Ok(subtable) = subtable else {
                continue;
            };
            applied = pair_values(&subtable, first_glyph, second_glyph);
            if applied.is_some() {
                break;
            }
        }
        let Some((first_advance, second_advance, has_second)) = applied else {
            at += 1;
            continue;
        };
        if let Some(glyph) = glyphs.get_mut(at) {
            glyph.advance = glyph.advance.saturating_add(em_mult(first_advance, scale));
        }
        if let Some(glyph) = glyphs.get_mut(at + 1) {
            glyph.advance = glyph.advance.saturating_add(em_mult(second_advance, scale));
        }
        at += 1;
        if has_second {
            at += 1;
        }
    }
}

/// The `XAdvance`s a pair subtable gives `first` then `second`, and
/// whether its second value format is not empty; `None` where it does
/// not cover the pair.
fn pair_values(
    subtable: &PairPos<'_>,
    first: GlyphId,
    second: GlyphId,
) -> Option<(i16, i16, bool)> {
    match subtable {
        PairPos::Format1(format) => {
            let covered = format.coverage().ok()?.get(first)?;
            let set = format.pair_sets().get(usize::from(covered)).ok()?;
            let record = set
                .pair_value_records()
                .iter()
                .filter_map(Result::ok)
                .find(|record| GlyphId::from(record.second_glyph()) == second)?;
            Some((
                record.value_record1().x_advance().unwrap_or_default(),
                record.value_record2().x_advance().unwrap_or_default(),
                !format.value_format2().is_empty(),
            ))
        }
        PairPos::Format2(format) => {
            format.coverage().ok()?.get(first)?;
            let first_class = format.class_def1().ok()?.get(first);
            let second_class = format.class_def2().ok()?.get(second);
            if first_class >= format.class1_count() || second_class >= format.class2_count() {
                return None;
            }
            let row = format.class1_records().get(usize::from(first_class)).ok()?;
            let cell = row.class2_records().get(usize::from(second_class)).ok()?;
            Some((
                cell.value_record1().x_advance().unwrap_or_default(),
                cell.value_record2().x_advance().unwrap_or_default(),
                !format.value_format2().is_empty(),
            ))
        }
    }
}
