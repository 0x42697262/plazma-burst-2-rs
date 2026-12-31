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
//! keeps positions, then the `kern` lookups of the font's positioning
//! table applied (pair adjustments, their values scaled by
//! `(size << 16) / unitsPerEm` and rounded as `HarfBuzz`'s `em_mult`, the
//! second glyph found over the glyphs the lookup skips), a mark's
//! advance set to 0 (`zero_mark_widths_by_gdef`, late), a default
//! ignorable's advance set to 0 (`hb_ot_zero_width_default_ignorables`),
//! the glyphs of a right to left run reversed into visual order, each
//! default ignorable's glyph replaced by the font's space
//! (`hb_ot_hide_default_ignorables`), and each position with a fraction
//! rounded to whole pixels (`RoundHarfBuzzBufferPositions`, the font
//! having no subpixel positioning). Letter spacing is added last
//! (`ShapeResult::ApplySpacing`).
//!
//! # Incomplete
//! Only pair adjustments (`PairPos` formats 1 and 2) of the `kern`
//! feature are applied (no mark attachment, `mark` and `mkmk`, nor
//! cursive attachment, `curs`, nor the Arabic shaper's reordering of
//! modifier combining marks); `HarfBuzz`'s normalization (the
//! decomposition and composition of characters the font lacks, its
//! fallback widths of the spaces of U+2000 to U+200A) is not applied. A
//! character neither the web font nor a bundled fallback font holds
//! (only Hebrew and Arabic are bundled) is the web font's `.notdef`,
//! where the browser would find a system font for it.
//!
//! The characters of a run the web font lacks (whose cluster shaped to
//! `.notdef`) are shaped again, as `HarfBuzzShaper` does with the next
//! font of its `FontFallbackIterator`: each range of such clusters in
//! the fallback font the browser takes for the range's first character
//! (the first of [`FALLBACK_FONTS`] holding it, its fontconfig order),
//! with the run's characters around it as context; what that font lacks
//! goes on to the next font found that way, unless none is left. Each
//! range shaped in one font is a run of its own, in visual order. Hebrew
//! falls back to Noto Sans Hebrew, which matches the browser's to the
//! pixel; Arabic in a font without it falls back to Noto Nastaliq Urdu,
//! whose cursive attachment and mark positions are not applied (above),
//! so its widths match the browser's and its ink does not.
//!
//! [`FALLBACK_FONTS`]: crate::Font
use crate::arabic::forms;
use crate::layout::{Context, Entry, MARK, Mask, Table, glyph_properties};
use crate::prepare::items;
use crate::script::{Direction, Plan, Shaper, runs};
use crate::unicode::{SPACE, glyph_character, ignorable, is_zero_width_space, mirror};
use num_traits::ToPrimitive;
use skrifa::raw::TableProvider;
use skrifa::raw::tables::gpos::{PairPos, PositionSubtables};
use skrifa::{FontRef, GlyphId, MetadataProvider, Tag};
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

/// One fixed point unit of `HarfBuzz`'s positions, `1 << 16`.
const POSITION_ONE: f32 = 65_536.0;

/// The no-break space, which `ComputeSpacing` treats as a space.
const NO_BREAK_SPACE: char = '\u{A0}';

/// The tag of the kerning feature.
const KERN: Tag = Tag::new(b"kern");

/// One shaped glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShapedGlyph {
    /// The face of the font the glyph is of: 0 for the web font, `n`
    /// for the `n`th fallback font.
    pub face: usize,
    /// The glyph.
    pub glyph: u32,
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
    /// `(size << 16) / unitsPerEm`, `None` for a font without units.
    scale: Option<i64>,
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
                .map(|units| (i64::from(float_to_position(size)) << 16) / i64::from(units));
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
            let mut item_runs: Vec<(Vec<ShapedGlyph>, bool)> = runs(&item.characters)
                .into_iter()
                .filter_map(|(start, end, script)| {
                    let characters = item.characters.get(start..end)?;
                    let plan = Plan::new(characters, script, item.is_right_to_left);
                    let shaped =
                        shape_with_fallback(&shapers, &item.characters, (start, end), &plan);
                    Some(
                        shaped
                            .into_iter()
                            .map(|glyphs| (glyphs, plan.is_cursive))
                            .collect::<Vec<_>>(),
                    )
                })
                .flatten()
                .collect();
            if item.is_right_to_left {
                item_runs.reverse();
            }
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
/// holes): the runs of each font's ranges, in visual order.
fn shape_with_fallback(
    shapers: &[RunShaper<'_, '_>],
    word: &[char],
    (start, end): (usize, usize),
    plan: &Plan,
) -> Vec<Vec<ShapedGlyph>> {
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
    if plan.shaped == Direction::RightToLeft {
        done.reverse();
    }
    done.into_iter()
        .map(|(_, glyphs)| glyphs)
        .filter(|glyphs| !glyphs.is_empty())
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
        if let Some(scale) = self.scale {
            for (lookup, properties) in kern_lookups(&self.font, plan) {
                let context = Context {
                    font: &self.font,
                    table: Table::Positioning,
                    properties,
                    is_auto_joiner: true,
                    mask: Mask::Global.bit(),
                };
                apply_pair_lookup(&context, lookup, &mut entries, scale);
            }
        }
        for entry in &mut entries {
            if glyph_properties(&self.font, entry) & MARK != 0 {
                entry.advance = 0;
            }
        }
        for entry in &mut entries {
            if entry.is_default_ignorable() {
                entry.advance = 0;
            }
        }
        if plan.shaped == Direction::RightToLeft {
            entries.reverse();
        }
        self.hide_default_ignorables(&mut entries);
        entries
            .into_iter()
            .map(|entry| ShapedGlyph {
                face: self.face,
                glyph: entry.glyph.to_u32(),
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

/// The lookups of the `kern` feature of the plan's script in its default
/// language system, sorted (`HarfBuzz` applies a stage's lookups in index
/// order), each with its flags and mark filtering set.
fn kern_lookups(font: &FontRef<'_>, plan: &Plan) -> Vec<(u16, u32)> {
    let Ok(gpos) = font.gpos() else {
        return Vec::new();
    };
    let (Ok(scripts), Ok(features), Ok(list)) =
        (gpos.script_list(), gpos.feature_list(), gpos.lookup_list())
    else {
        return Vec::new();
    };
    let Some(language) = plan.language(&scripts) else {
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
        .into_iter()
        .filter_map(|index| {
            let lookup = list.lookups().get(usize::from(index)).ok()?;
            let flags = u32::from(lookup.lookup_flag().to_bits());
            let set = lookup.mark_filtering_set().map_or(0, u32::from);
            Some((index, flags | set.wrapping_shl(16)))
        })
        .collect()
}

/// `em_mult`: a value of the font's units in 16.16 positions.
fn em_mult(value: i16, scale: i64) -> i32 {
    i32::try_from((i64::from(value) * scale + 32_768) >> 16).unwrap_or_default()
}

/// The pair adjustment lookup `index` applied to `entries` forward, as
/// `HarfBuzz` applies a lookup: at each glyph the lookup's flags keep, its
/// subtables are tried in order with the next glyph it does not skip; one
/// that matches moves to that glyph, or past it where it adjusts it.
fn apply_pair_lookup(context: &Context<'_>, index: u16, entries: &mut [Entry], scale: i64) {
    let Ok(gpos) = context.font.gpos() else {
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
    while let Some(first) = entries.get(at) {
        let first_glyph = first.glyph;
        let is_kept = context.has_mask(first) && context.keeps(first);
        let second = context.next(entries, at, false, None).filter(|_| is_kept);
        let Some(second) = second else {
            at += 1;
            continue;
        };
        let Some(second_glyph) = entries.get(second).map(|entry| entry.glyph) else {
            break;
        };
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
        if let Some(entry) = entries.get_mut(at) {
            entry.advance = entry.advance.saturating_add(em_mult(first_advance, scale));
        }
        if let Some(entry) = entries.get_mut(second) {
            entry.advance = entry.advance.saturating_add(em_mult(second_advance, scale));
        }
        at = second;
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
