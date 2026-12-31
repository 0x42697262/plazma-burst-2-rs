//! The canvas's shaping of a text in a web font, as the pinned browser
//! shapes it: the text cut into items ([`crate::prepare`]: words of one
//! direction, in visual order), each item cut into script runs
//! ([`crate::script`]), and each run shaped as `HarfBuzz` shapes it
//! (`hb_ot_shape_internal`): its characters in logical order (reversed
//! where the script is written the other way), a character of a right to
//! left run replaced by its mirror where the font has it (else marked for
//! `rtlm`, `hb_ot_rotate_chars`), each mapped to a glyph by the font's
//! character map, the glyphs substituted ([`crate::substitution`]), each
//! glyph given its advance as Skia's Fontations scaler gives it without
//! linear metrics (the font's advance at the size, or the advance the
//! hinting adjusted rounded, where it is not 0 and differs,
//! `generateMetrics`), rounded to a whole pixel (Blink's advances for a
//! font without subpixel positioning), in 16.16 fixed point as `HarfBuzz`
//! keeps positions, then the lookups of the font's positioning table
//! applied ([`crate::positioning`]: adjustments, cursive and mark
//! attachments, contexts), a mark's advance set to 0
//! (`zero_mark_widths_by_gdef`, late; its offset moved back by it where
//! the font has no positioning table and the run is left to right), a
//! default ignorable's advance and horizontal offset set to 0
//! (`hb_ot_zero_width_default_ignorables`), each attached glyph given the
//! offsets of what it is attached to
//! ([`crate::positioning::finish_offsets`]), the glyphs of a right to
//! left run reversed into visual order, each default ignorable's glyph
//! replaced by the font's space (`hb_ot_hide_default_ignorables`), and
//! each advance and offset with a fraction rounded to whole pixels
//! (`RoundHarfBuzzBufferPositions`, the font having no subpixel
//! positioning). Letter spacing is added last
//! (`ShapeResult::ApplySpacing`). A glyph's offsets move its ink and its
//! drawing (`GlyphOffset`, its vertical offset turned downwards).
//!
//! # Incomplete
//! The Arabic shaper's reordering of modifier combining marks and
//! `HarfBuzz`'s normalization (the decomposition and composition of
//! characters the font lacks, its fallback widths of the spaces of U+2000
//! to U+200A) are not applied. A character neither the web font nor a
//! bundled fallback font holds (only Hebrew and Arabic are bundled) is
//! the web font's `.notdef`, where the browser would find a system font
//! for it. The browser's vectorized ink accumulator
//! (`ComputeRunInkBoundsVectorized`, for runs of 16 glyphs or more where
//! its build defines `USE_SIMD_FOR_COMPUTING_GLYPH_BOUNDS`) is not
//! ported: every run is measured by the scalar one.
//!
//! The characters of a run the web font lacks (whose cluster shaped to
//! `.notdef`) are shaped again, as `HarfBuzzShaper` does with the next
//! font of its `FontFallbackIterator`: each range of such clusters in
//! the fallback font the browser takes for the range's first character
//! (the first of [`FALLBACK_FONTS`] holding it, its fontconfig order),
//! with the run's characters around it as context; what that font lacks
//! goes on to the next font found that way, unless none is left. Each
//! range shaped in one font is a run of its own; an item's runs are in
//! the order of their first characters, reversed in a right to left item
//! (`ShapeResult::InsertRun`). Hebrew falls back to Noto Sans Hebrew,
//! Arabic in a font without it to Noto Nastaliq Urdu.
//!
//! [`FALLBACK_FONTS`]: crate::Font
use crate::arabic::forms;
use crate::layout::{Entry, MARK, Mask, glyph_properties};
use crate::prepare::items;
use crate::script::{Direction, Plan, Shaper, runs};
use crate::unicode::{SPACE, glyph_character, ignorable, is_zero_width_space, mirror};
use num_traits::ToPrimitive;
use skrifa::raw::TableProvider;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

/// One fixed point unit of `HarfBuzz`'s positions, `1 << 16`.
const POSITION_ONE: f32 = 65_536.0;

/// The no-break space, which `ComputeSpacing` treats as a space.
const NO_BREAK_SPACE: char = '\u{A0}';

/// One shaped glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShapedGlyph {
    /// The face of the font the glyph is of: 0 for the web font, `n`
    /// for the `n`th fallback font.
    pub face: usize,
    /// The glyph.
    pub glyph: u32,
    /// Its horizontal offset in `HarfBuzz`'s 16.16 positions.
    pub horizontal_offset: i32,
    /// Its vertical offset in `HarfBuzz`'s 16.16 positions, up.
    pub vertical_offset: i32,
    /// Its advance in `HarfBuzz`'s 16.16 positions.
    pub advance: i32,
    /// The index in its item of the character it came from.
    pub cluster: usize,
}

/// One shaped item: its script runs in visual order, each run's glyphs in
/// visual order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShapedWord {
    /// Each run's glyphs.
    pub runs: Vec<Vec<ShapedGlyph>>,
}

impl ShapedWord {
    /// The advance of a run, its glyphs' advances summed in single
    /// precision.
    #[must_use]
    pub fn run_width(run: &[ShapedGlyph]) -> f32 {
        run.iter()
            .map(|glyph| position_to_float(glyph.advance))
            .sum()
    }

    /// The advance of the item, its runs' widths added
    /// (`ShapeResult::Width`).
    #[must_use]
    pub fn width(&self) -> f32 {
        self.runs
            .iter()
            .fold(0.0, |total, run| total + Self::run_width(run))
    }
}

/// The shaped items of a text, in visual order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shaped {
    /// Each item.
    pub words: Vec<ShapedWord>,
}

impl Shaped {
    /// The width of the whole text, each item's width added in turn.
    #[must_use]
    pub fn width(&self) -> f32 {
        self.words
            .iter()
            .fold(0.0, |total, word| total + word.width())
    }
}

/// `HarfBuzzPositionToFloat`.
#[must_use]
pub fn position_to_float(position: i32) -> f32 {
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

/// What a run is shaped with.
struct RunShaper<'font, 'instance> {
    /// The font's face, 0 for the web font.
    face: usize,
    /// The font.
    font: FontRef<'font>,
    /// The size in pixels.
    size: f32,
    /// The hinting instance of the size.
    instance: Option<&'instance skrifa::outline::HintingInstance>,
    /// The font's scale at the size, `None` for a font without units.
    scale: Option<crate::positioning::Scale>,
    /// Whether the text has letter spacing.
    is_spaced: bool,
}

/// A font and the hinting instance of the size it is shaped at.
pub(crate) type HintedFont<'font, 'instance> = (
    FontRef<'font>,
    Option<&'instance skrifa::outline::HintingInstance>,
);

/// The shaping of `text` in the first of `fonts` (the web font, the
/// fallback fonts after it) at `size` pixels, each hinted by its
/// instance, with `letter_spacing` pixels of letter spacing.
pub(crate) fn shape(
    fonts: &[HintedFont<'_, '_>],
    (text, size, letter_spacing): (&str, f32, f32),
) -> Shaped {
    let shapers: Vec<RunShaper<'_, '_>> = fonts
        .iter()
        .enumerate()
        .map(|(face, (font, instance))| {
            let scale = font
                .head()
                .ok()
                .map(|head| head.units_per_em())
                .filter(|units| *units != 0)
                .map(|units| {
                    let font_scale = float_to_position(size);
                    crate::positioning::Scale {
                        whole: (i64::from(font_scale) << 16) / i64::from(units),
                        float: font_scale.to_f32().unwrap_or_default() / f32::from(units),
                    }
                });
            RunShaper {
                face,
                font: font.clone(),
                size,
                instance: *instance,
                scale,
                is_spaced: letter_spacing != 0.0,
            }
        })
        .collect();
    let words = items(text)
        .into_iter()
        .map(|item| {
            let mut placed: Vec<(usize, Vec<ShapedGlyph>, bool)> = runs(&item.characters)
                .into_iter()
                .filter_map(|(start, end, script)| {
                    let characters = item.characters.get(start..end)?;
                    let plan = Plan::new(characters, script, item.is_right_to_left);
                    let shaped =
                        shape_with_fallback(&shapers, &item.characters, (start, end), &plan);
                    Some(
                        shaped
                            .into_iter()
                            .map(|(first, glyphs)| (first, glyphs, plan.is_cursive))
                            .collect::<Vec<_>>(),
                    )
                })
                .flatten()
                .collect();
            placed.sort_by_key(|(first, _, _)| *first);
            if item.is_right_to_left {
                placed.reverse();
            }
            let mut item_runs: Vec<(Vec<ShapedGlyph>, bool)> = placed
                .into_iter()
                .map(|(_, glyphs, is_cursive)| (glyphs, is_cursive))
                .collect();
            for (glyphs, is_cursive) in &mut item_runs {
                apply_letter_spacing(glyphs, &item.characters, letter_spacing, *is_cursive);
            }
            ShapedWord {
                runs: item_runs.into_iter().map(|(glyphs, _)| glyphs).collect(),
            }
        })
        .collect();
    Shaped { words }
}

/// The run of `word`'s characters from `start` to `end` shaped by
/// `plan` in the first of `shapers`, its clusters that came out
/// `.notdef` shaped again in the fallback fonts (`HarfBuzzShaper`'s
/// holes): the runs of each font's ranges, each with its first
/// character, in logical order.
fn shape_with_fallback(
    shapers: &[RunShaper<'_, '_>],
    word: &[char],
    (start, end): (usize, usize),
    plan: &Plan,
) -> Vec<(usize, Vec<ShapedGlyph>)> {
    let mut done: Vec<(usize, Vec<ShapedGlyph>)> = Vec::new();
    let mut queue: Vec<(usize, usize, usize)> = vec![(0, start, end)];
    let mut tried: Vec<usize> = Vec::new();
    while let Some((face, from, to)) = queue.pop() {
        let Some(shaper) = shapers.get(face) else {
            continue;
        };
        let glyphs = shaper.shape_run(word, (from, to), plan);
        for (range_start, range_end, is_missing) in cluster_ranges(&glyphs, (from, to)) {
            let kept: Vec<ShapedGlyph> = glyphs
                .iter()
                .filter(|glyph| (range_start..range_end).contains(&glyph.cluster))
                .copied()
                .collect();
            if !is_missing {
                done.push((range_start, kept));
                continue;
            }
            if !tried.contains(&face) {
                tried.push(face);
            }
            let next = word.get(range_start).and_then(|hint| {
                shapers
                    .iter()
                    .skip(1)
                    .find(|candidate| {
                        !tried.contains(&candidate.face) && candidate.glyph_of(*hint).is_some()
                    })
                    .map(|candidate| candidate.face)
            });
            match next {
                Some(next) => queue.push((next, range_start, range_end)),
                None => done.push((range_start, kept)),
            }
        }
    }
    done.sort_by_key(|(range_start, _)| *range_start);
    done.into_iter()
        .filter(|(_, glyphs)| !glyphs.is_empty())
        .collect()
}

/// The ranges of characters from `from` to `to` in logical order, each
/// with whether its clusters hold a `.notdef` glyph among `glyphs`: a
/// character belongs to the cluster of the greatest cluster start not
/// after it.
fn cluster_ranges(glyphs: &[ShapedGlyph], (from, to): (usize, usize)) -> Vec<(usize, usize, bool)> {
    let mut starts: Vec<usize> = glyphs.iter().map(|glyph| glyph.cluster).collect();
    starts.sort_unstable();
    starts.dedup();
    let is_missing = |cluster: usize| {
        glyphs
            .iter()
            .any(|glyph| glyph.cluster == cluster && glyph.glyph == GlyphId::NOTDEF.to_u32())
    };
    let mut ranges: Vec<(usize, usize, bool)> = Vec::new();
    for at in from..to {
        let cluster = starts
            .iter()
            .copied()
            .filter(|cluster| *cluster <= at)
            .max()
            .unwrap_or(from);
        let missing = is_missing(cluster);
        match ranges.last_mut() {
            Some((_, range_end, last_missing)) if *last_missing == missing => *range_end = at + 1,
            _ => ranges.push((at, at + 1, missing)),
        }
    }
    ranges
}

impl RunShaper<'_, '_> {
    /// The glyph of `character` in the font's character map, as Blink's
    /// glyph lookup asks for it.
    fn glyph_of(&self, character: char) -> Option<GlyphId> {
        self.font.charmap().map(glyph_character(character))
    }

    /// `hb_ot_shape_internal` of the run of `characters` of `word`, the
    /// first at `start` in it, by `plan`: its glyphs in visual order.
    fn shape_run(
        &self,
        word: &[char],
        (start, end): (usize, usize),
        plan: &Plan,
    ) -> Vec<ShapedGlyph> {
        let characters = word.get(start..end).unwrap_or_default();
        let mut logical: Vec<(char, usize)> = characters
            .iter()
            .enumerate()
            .map(|(offset, character)| (*character, start + offset))
            .collect();
        if plan.target != plan.shaped {
            logical.reverse();
        }
        let forms = match plan.shaper {
            Shaper::Arabic => {
                let shown: Vec<char> = logical.iter().map(|(character, _)| *character).collect();
                let before: Vec<char> = word
                    .get(..start)
                    .unwrap_or_default()
                    .iter()
                    .rev()
                    .copied()
                    .collect();
                let after = word.get(end..).unwrap_or_default();
                forms(&shown, &before, after)
            }
            Shaper::Default => vec![None; logical.len()],
        };
        let mut entries: Vec<Entry> = logical
            .into_iter()
            .zip(forms)
            .map(|((character, cluster), form)| {
                let mirrored = if plan.target == Direction::RightToLeft {
                    mirror(character).filter(|found| self.glyph_of(*found).is_some())
                } else {
                    None
                };
                let shown = mirrored.unwrap_or(character);
                let is_mirroring = plan.target == Direction::RightToLeft && mirrored.is_none();
                let mut mask = Mask::Global.bit();
                if is_mirroring {
                    mask |= Mask::Mirroring.bit();
                }
                if let Some(form) = form {
                    mask |= Mask::Form(form).bit();
                }
                Entry {
                    glyph: self.glyph_of(shown).unwrap_or(GlyphId::NOTDEF),
                    cluster,
                    ignorable: ignorable(character),
                    is_substituted: false,
                    mask,
                    is_mark_character: character.general_category()
                        == GeneralCategory::NonspacingMark,
                    advance: 0,
                    vertical_advance: 0,
                    horizontal_offset: 0,
                    vertical_offset: 0,
                    attach_chain: 0,
                    attach_type: 0,
                    ligature: 0,
                    is_ligated: false,
                    is_multiplied: false,
                    class_guess: None,
                }
            })
            .collect();
        crate::substitution::substitute(&self.font, plan, &mut entries, self.is_spaced);
        let metrics = self.font.glyph_metrics(
            skrifa::prelude::Size::new(self.size),
            skrifa::prelude::LocationRef::default(),
        );
        for entry in &mut entries {
            let linear = metrics.advance_width(entry.glyph).unwrap_or_default();
            let advance = scaler_advance(&self.font, entry.glyph, linear, self.instance);
            entry.advance = float_to_position((advance + 0.5).floor());
        }
        let has_positioning = self.font.gpos().is_ok();
        if let Some(scale) = self.scale {
            crate::positioning::position(&self.font, plan, &mut entries, scale);
        }
        let adjusts_offsets = !has_positioning && plan.shaped == Direction::LeftToRight;
        for entry in &mut entries {
            if glyph_properties(&self.font, entry) & MARK != 0 {
                if adjusts_offsets {
                    entry.horizontal_offset = entry.horizontal_offset.saturating_sub(entry.advance);
                    entry.vertical_offset =
                        entry.vertical_offset.saturating_sub(entry.vertical_advance);
                }
                entry.advance = 0;
                entry.vertical_advance = 0;
            }
        }
        for entry in &mut entries {
            if entry.is_default_ignorable() {
                entry.advance = 0;
                entry.vertical_advance = 0;
                entry.horizontal_offset = 0;
            }
        }
        crate::positioning::finish_offsets(&mut entries, plan.shaped);
        if plan.shaped == Direction::RightToLeft {
            entries.reverse();
        }
        self.hide_default_ignorables(&mut entries);
        entries
            .into_iter()
            .map(|entry| ShapedGlyph {
                face: self.face,
                glyph: entry.glyph.to_u32(),
                horizontal_offset: round_position(entry.horizontal_offset),
                vertical_offset: round_position(entry.vertical_offset),
                advance: round_position(entry.advance),
                cluster: entry.cluster,
            })
            .collect()
    }

    /// `hb_ot_hide_default_ignorables`: each default ignorable's glyph
    /// replaced by the font's space, or removed where the font has none.
    fn hide_default_ignorables(&self, entries: &mut Vec<Entry>) {
        match self.glyph_of(SPACE) {
            Some(space) => {
                for entry in entries.iter_mut() {
                    if entry.is_default_ignorable() {
                        entry.glyph = space;
                    }
                }
            }
            None => entries.retain(|entry| !entry.is_default_ignorable()),
        }
    }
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

/// `ShapeResult::ApplySpacing` of `letter_spacing` pixels to a run's
/// `glyphs` of an item of `characters`: the last glyph of each cluster
/// gets the spacing (`ComputeSpacing`) unless the cluster's character is
/// a zero width space, or the run is of a cursive script and the
/// character is not a space (`IgnoreLetterSpacingInCursiveScripts`);
/// nothing where the spacing is 0.
fn apply_letter_spacing(
    glyphs: &mut [ShapedGlyph],
    characters: &[char],
    letter_spacing: f32,
    is_cursive: bool,
) {
    let spacing = layout_unit(letter_spacing);
    if spacing == 0 {
        return;
    }
    let clusters: Vec<usize> = glyphs.iter().map(|glyph| glyph.cluster).collect();
    for (index, glyph) in glyphs.iter_mut().enumerate() {
        if clusters.get(index + 1) == Some(&glyph.cluster) {
            continue;
        }
        let Some(character) = characters.get(glyph.cluster) else {
            continue;
        };
        let is_space = crate::unicode::is_treated_as_space(*character)
            || *character == NO_BREAK_SPACE
            || crate::unicode::is_canvas_space(*character);
        let applies = !is_cursive || is_space;
        if !is_zero_width_space(*character) && applies {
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
    let adjusted =
        instance.and_then(|instance| crate::outline::hinted_advance(font, glyph, instance));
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
