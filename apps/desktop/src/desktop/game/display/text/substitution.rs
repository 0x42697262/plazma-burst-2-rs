//! The glyph substitutions `HarfBuzz` applies to a word before its
//! positions: the lookups of the font's substitution table that the
//! default features of a horizontal, left to right text name (`rvrn`, in
//! a stage of its own; then `ltra`, `ltrm`, `ccmp`, `locl`, `rlig`,
//! `calt`, `clig`, `liga` and `rclt`, whose lookups make one stage;
//! with letter spacing Blink turns `liga`, `clig` and `calt` off,
//! `FontFeatureRange::FromFontDescription`),
//! taken from the default language system of the first script of
//! [`SCRIPTS`] the font has, each stage's lookups applied in index order,
//! each lookup over the whole word from its first glyph (`apply_forward`):
//! at each glyph its subtables are tried in order and the first that
//! applies moves past what it wrote.
//!
//! The lookup flags' skipping of marks, ligatures and base glyphs is not
//! needed by the page's fonts: every lookup these features reach in the
//! scripts tried here has the flags 0 (`Roboto`: lookup 0 of `liga`;
//! `DejaVuSansMono`: the chained context lookup 1 of `ccmp` and the
//! single lookup 9 it calls; `EuropeExt` has no substitution table), and
//! none of the three fonts has a reverse chained lookup (type 8). Their
//! lookups that ignore marks (flags `0x9`) belong to the Arabic script's
//! features alone.
//!
//! # Incomplete
//! A text is shaped as one left to right run of the script tried here:
//! a run of a right to left script (Hebrew, Arabic, with its joining
//! forms and the lookups that skip marks) is not itemized, reordered or
//! shaped as `HarfBuzz` shapes it.
use skrifa::raw::tables::gsub::{SubstitutionLookup, SubstitutionSubtables};
use skrifa::raw::tables::layout::{
    ChainedSequenceContext, ClassDef, CoverageTable, LangSys, SequenceContext, SequenceLookupRecord,
};
use skrifa::raw::{FontRef, TableProvider};
use skrifa::{GlyphId, Tag};

/// The script tags tried for a Latin text, in `HarfBuzz`'s order.
pub(crate) const SCRIPTS: [Tag; 3] = [Tag::new(b"latn"), Tag::new(b"DFLT"), Tag::new(b"dflt")];

/// The features of the first stage.
const FIRST_STAGE: [Tag; 1] = [Tag::new(b"rvrn")];

/// The features of the second stage.
const SECOND_STAGE: [Tag; 9] = [
    Tag::new(b"ltra"),
    Tag::new(b"ltrm"),
    Tag::new(b"ccmp"),
    Tag::new(b"locl"),
    Tag::new(b"rlig"),
    Tag::new(b"calt"),
    Tag::new(b"clig"),
    Tag::new(b"liga"),
    Tag::new(b"rclt"),
];

/// The features letter spacing turns off.
const SPACED_OFF: [Tag; 3] = [Tag::new(b"liga"), Tag::new(b"clig"), Tag::new(b"calt")];

/// How deep a contextual lookup may call others (`HB_MAX_NESTING_LEVEL`).
const MAXIMUM_NESTING: u8 = 64;

/// The glyphs of a word and the cluster of each: the index of the
/// character it came from (`HarfBuzz`'s cluster values, a ligature taking
/// the first of its components', a multiple substitution's glyphs sharing
/// theirs).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Buffer {
    /// The glyphs.
    glyphs: Vec<GlyphId>,
    /// Each glyph's cluster.
    clusters: Vec<usize>,
}

/// `glyphs`, one a character in order, with the font's substitutions
/// applied, each with its cluster; `is_spaced` where the text has letter
/// spacing.
pub(crate) fn substitute(
    font: &FontRef<'_>,
    glyphs: Vec<GlyphId>,
    is_spaced: bool,
) -> Vec<(GlyphId, usize)> {
    let clusters = (0..glyphs.len()).collect();
    let mut buffer = Buffer { glyphs, clusters };
    let second: Vec<Tag> = SECOND_STAGE
        .iter()
        .copied()
        .filter(|tag| !(is_spaced && SPACED_OFF.contains(tag)))
        .collect();
    for stage in [&FIRST_STAGE[..], &second[..]] {
        for lookup in stage_lookups(font, stage) {
            let mut at = 0;
            while at < buffer.glyphs.len() {
                at = apply_at(font, lookup, &mut buffer, at, MAXIMUM_NESTING).unwrap_or(at + 1);
            }
        }
    }
    buffer.glyphs.into_iter().zip(buffer.clusters).collect()
}

/// The sorted indices of the lookups `features` name in the default
/// language system of the font's script.
fn stage_lookups(font: &FontRef<'_>, features: &[Tag]) -> Vec<u16> {
    let Ok(gsub) = font.gsub() else {
        return Vec::new();
    };
    let (Ok(scripts), Ok(list)) = (gsub.script_list(), gsub.feature_list()) else {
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
        let Some(record) = list.feature_records().get(usize::from(index.get())) else {
            continue;
        };
        if !features.contains(&record.feature_tag()) {
            continue;
        }
        let Ok(feature) = record.feature(list.offset_data()) else {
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

/// The lookup of index `index`.
fn lookup_of<'font>(font: &FontRef<'font>, index: u16) -> Option<SubstitutionLookup<'font>> {
    font.gsub()
        .ok()?
        .lookup_list()
        .ok()?
        .lookups()
        .get(usize::from(index))
        .ok()
}

/// Lookup `index` applied once at `at`: the first subtable that applies
/// writes, and the position after what it wrote is given; `None` where
/// none applies.
fn apply_at(
    font: &FontRef<'_>,
    index: u16,
    buffer: &mut Buffer,
    at: usize,
    nesting: u8,
) -> Option<usize> {
    let lookup = lookup_of(font, index)?;
    let glyph = *buffer.glyphs.get(at)?;
    match lookup.subtables().ok()? {
        SubstitutionSubtables::Single(subtables) => {
            for subtable in subtables.iter().filter_map(Result::ok) {
                if let Some(replaced) = single(&subtable, glyph) {
                    *buffer.glyphs.get_mut(at)? = replaced;
                    return Some(at + 1);
                }
            }
            None
        }
        SubstitutionSubtables::Multiple(subtables) => {
            for subtable in subtables.iter().filter_map(Result::ok) {
                let Some(covered) = subtable.coverage().ok().and_then(|table| table.get(glyph))
                else {
                    continue;
                };
                let sequence = subtable.sequences().get(usize::from(covered)).ok()?;
                let written: Vec<GlyphId> = sequence
                    .substitute_glyph_ids()
                    .iter()
                    .map(|id| GlyphId::from(id.get()))
                    .collect();
                let count = written.len();
                let cluster = *buffer.clusters.get(at)?;
                buffer.glyphs.splice(at..=at, written);
                buffer.clusters.splice(at..=at, vec![cluster; count]);
                return Some(at + count);
            }
            None
        }
        SubstitutionSubtables::Alternate(subtables) => {
            for subtable in subtables.iter().filter_map(Result::ok) {
                let Some(covered) = subtable.coverage().ok().and_then(|table| table.get(glyph))
                else {
                    continue;
                };
                let set = subtable.alternate_sets().get(usize::from(covered)).ok()?;
                let first = set.alternate_glyph_ids().first()?;
                *buffer.glyphs.get_mut(at)? = GlyphId::from(first.get());
                return Some(at + 1);
            }
            None
        }
        SubstitutionSubtables::Ligature(subtables) => {
            for subtable in subtables.iter().filter_map(Result::ok) {
                let Some(covered) = subtable.coverage().ok().and_then(|table| table.get(glyph))
                else {
                    continue;
                };
                let set = subtable.ligature_sets().get(usize::from(covered)).ok()?;
                for ligature in set.ligatures().iter().filter_map(Result::ok) {
                    let components = ligature.component_glyph_ids();
                    let matches = components.iter().enumerate().all(|(offset, component)| {
                        buffer.glyphs.get(at + 1 + offset) == Some(&GlyphId::from(component.get()))
                    });
                    if matches {
                        let end = at + 1 + components.len();
                        let cluster = buffer.clusters.get(at..end)?.iter().copied().min()?;
                        buffer
                            .glyphs
                            .splice(at..end, [GlyphId::from(ligature.ligature_glyph())]);
                        buffer.clusters.splice(at..end, [cluster]);
                        return Some(at + 1);
                    }
                }
            }
            None
        }
        SubstitutionSubtables::Contextual(subtables) => {
            for subtable in subtables.iter().filter_map(Result::ok) {
                let rules = context_rules(&subtable, glyph);
                if let Some(end) = apply_rules(font, &rules, buffer, at, nesting) {
                    return Some(end);
                }
            }
            None
        }
        SubstitutionSubtables::ChainContextual(subtables) => {
            for subtable in subtables.iter().filter_map(Result::ok) {
                let rules = chain_rules(&subtable, glyph);
                if let Some(end) = apply_rules(font, &rules, buffer, at, nesting) {
                    return Some(end);
                }
            }
            None
        }
        SubstitutionSubtables::Reverse(_) | SubstitutionSubtables::EmptyExtension => None,
    }
}

/// A single substitution's glyph for `glyph`, `None` where it does not
/// cover it.
fn single(
    subtable: &skrifa::raw::tables::gsub::SingleSubst<'_>,
    glyph: GlyphId,
) -> Option<GlyphId> {
    match subtable {
        skrifa::raw::tables::gsub::SingleSubst::Format1(format) => {
            format.coverage().ok()?.get(glyph)?;
            let sum = i64::from(glyph.to_u32()) + i64::from(format.delta_glyph_id());
            let wrapped = u16::try_from(sum.rem_euclid(65_536)).ok()?;
            Some(GlyphId::from(wrapped))
        }
        skrifa::raw::tables::gsub::SingleSubst::Format2(format) => {
            let covered = format.coverage().ok()?.get(glyph)?;
            let replaced = format.substitute_glyph_ids().get(usize::from(covered))?;
            Some(GlyphId::from(replaced.get()))
        }
    }
}

/// What a glyph of a rule must be.
#[derive(Clone)]
enum Match<'font> {
    /// That glyph.
    Glyph(GlyphId),
    /// One of that class.
    Class(Option<ClassDef<'font>>, u16),
    /// One the table covers.
    Covered(Option<CoverageTable<'font>>),
}

impl std::fmt::Debug for Match<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Match::Glyph(glyph) => write!(formatter, "Glyph({glyph})"),
            Match::Class(_, class) => write!(formatter, "Class({class})"),
            Match::Covered(_) => formatter.write_str("Covered"),
        }
    }
}

impl Match<'_> {
    /// Whether `glyph` is what the rule asks.
    fn accepts(&self, glyph: GlyphId) -> bool {
        match self {
            Match::Glyph(wanted) => *wanted == glyph,
            Match::Class(classes, wanted) => {
                classes.as_ref().map_or(0, |table| table.get(glyph)) == *wanted
            }
            Match::Covered(table) => table.as_ref().and_then(|table| table.get(glyph)).is_some(),
        }
    }
}

/// A contextual rule: the glyphs before the input (nearest first), the
/// input after its first glyph, the glyphs after it and the lookups it
/// applies.
#[derive(Debug, Clone)]
struct Rule<'font> {
    /// The backtrack, nearest first.
    backtrack: Vec<Match<'font>>,
    /// The input after its first glyph.
    input: Vec<Match<'font>>,
    /// The lookahead.
    lookahead: Vec<Match<'font>>,
    /// The lookups applied where it matches.
    records: Vec<SequenceLookupRecord>,
}

/// The glyphs of a sequence as matches.
fn glyph_matches(
    glyphs: &[skrifa::raw::types::BigEndian<skrifa::raw::types::GlyphId16>],
) -> Vec<Match<'static>> {
    glyphs
        .iter()
        .map(|glyph| Match::Glyph(GlyphId::from(glyph.get())))
        .collect()
}

/// The classes of a sequence as matches.
fn class_matches<'font>(
    classes: &[skrifa::raw::types::BigEndian<u16>],
    table: Option<&ClassDef<'font>>,
) -> Vec<Match<'font>> {
    classes
        .iter()
        .map(|class| Match::Class(table.cloned(), class.get()))
        .collect()
}

/// The rules of a chained context subtable to try at `glyph`, in order;
/// none where it does not cover it.
fn chain_rules<'font>(
    subtable: &ChainedSequenceContext<'font>,
    glyph: GlyphId,
) -> Vec<Rule<'font>> {
    match subtable {
        ChainedSequenceContext::Format1(format) => {
            let Some(covered) = format.coverage().ok().and_then(|table| table.get(glyph)) else {
                return Vec::new();
            };
            let Some(Ok(set)) = format.chained_seq_rule_sets().get(usize::from(covered)) else {
                return Vec::new();
            };
            set.chained_seq_rules()
                .iter()
                .filter_map(Result::ok)
                .map(|rule| Rule {
                    backtrack: glyph_matches(rule.backtrack_sequence()),
                    input: glyph_matches(rule.input_sequence()),
                    lookahead: glyph_matches(rule.lookahead_sequence()),
                    records: rule.seq_lookup_records().to_vec(),
                })
                .collect()
        }
        ChainedSequenceContext::Format2(format) => {
            if format
                .coverage()
                .ok()
                .and_then(|table| table.get(glyph))
                .is_none()
            {
                return Vec::new();
            }
            let (backtrack, input, lookahead) = (
                format.backtrack_class_def().ok(),
                format.input_class_def().ok(),
                format.lookahead_class_def().ok(),
            );
            let class = input.as_ref().map_or(0, |table| table.get(glyph));
            let Some(Ok(set)) = format.chained_class_seq_rule_sets().get(usize::from(class)) else {
                return Vec::new();
            };
            set.chained_class_seq_rules()
                .iter()
                .filter_map(Result::ok)
                .map(|rule| Rule {
                    backtrack: class_matches(rule.backtrack_sequence(), backtrack.as_ref()),
                    input: class_matches(rule.input_sequence(), input.as_ref()),
                    lookahead: class_matches(rule.lookahead_sequence(), lookahead.as_ref()),
                    records: rule.seq_lookup_records().to_vec(),
                })
                .collect()
        }
        ChainedSequenceContext::Format3(format) => {
            let coverages = format.input_coverages();
            let first = coverages.get(0).ok();
            if first.and_then(|table| table.get(glyph)).is_none() {
                return Vec::new();
            }
            let covered = |list: skrifa::raw::ArrayOfOffsets<
                'font,
                CoverageTable<'font>,
                skrifa::raw::types::Offset16,
            >| {
                list.iter()
                    .map(|table| Match::Covered(table.ok()))
                    .collect::<Vec<_>>()
            };
            let mut input = covered(coverages);
            if !input.is_empty() {
                input.remove(0);
            }
            vec![Rule {
                backtrack: covered(format.backtrack_coverages()),
                input,
                lookahead: covered(format.lookahead_coverages()),
                records: format.seq_lookup_records().to_vec(),
            }]
        }
    }
}

/// The rules of a context subtable to try at `glyph`, in order; none
/// where it does not cover it.
fn context_rules<'font>(subtable: &SequenceContext<'font>, glyph: GlyphId) -> Vec<Rule<'font>> {
    match subtable {
        SequenceContext::Format1(format) => {
            let Some(covered) = format.coverage().ok().and_then(|table| table.get(glyph)) else {
                return Vec::new();
            };
            let Some(Ok(set)) = format.seq_rule_sets().get(usize::from(covered)) else {
                return Vec::new();
            };
            set.seq_rules()
                .iter()
                .filter_map(Result::ok)
                .map(|rule| Rule {
                    backtrack: Vec::new(),
                    input: glyph_matches(rule.input_sequence()),
                    lookahead: Vec::new(),
                    records: rule.seq_lookup_records().to_vec(),
                })
                .collect()
        }
        SequenceContext::Format2(format) => {
            if format
                .coverage()
                .ok()
                .and_then(|table| table.get(glyph))
                .is_none()
            {
                return Vec::new();
            }
            let classes = format.class_def().ok();
            let class = classes.as_ref().map_or(0, |table| table.get(glyph));
            let Some(Ok(set)) = format.class_seq_rule_sets().get(usize::from(class)) else {
                return Vec::new();
            };
            set.class_seq_rules()
                .iter()
                .filter_map(Result::ok)
                .map(|rule| Rule {
                    backtrack: Vec::new(),
                    input: class_matches(rule.input_sequence(), classes.as_ref()),
                    lookahead: Vec::new(),
                    records: rule.seq_lookup_records().to_vec(),
                })
                .collect()
        }
        SequenceContext::Format3(format) => {
            let coverages = format.coverages();
            if coverages
                .get(0)
                .ok()
                .and_then(|table| table.get(glyph))
                .is_none()
            {
                return Vec::new();
            }
            let mut input: Vec<Match<'font>> = coverages
                .iter()
                .map(|table| Match::Covered(table.ok()))
                .collect();
            if !input.is_empty() {
                input.remove(0);
            }
            vec![Rule {
                backtrack: Vec::new(),
                input,
                lookahead: Vec::new(),
                records: format.seq_lookup_records().to_vec(),
            }]
        }
    }
}

/// The first of `rules` that matches at `at` applied (`apply_lookup`),
/// and the position after its input; `None` where none matches.
fn apply_rules(
    font: &FontRef<'_>,
    rules: &[Rule<'_>],
    buffer: &mut Buffer,
    at: usize,
    nesting: u8,
) -> Option<usize> {
    let rule = rules
        .iter()
        .find(|rule| matches_at(rule, &buffer.glyphs, at))?;
    let mut positions: Vec<usize> = (0..=rule.input.len()).map(|offset| at + offset).collect();
    let mut end = at + positions.len();
    if nesting == 0 {
        return Some(end);
    }
    for record in &rule.records {
        let index = usize::from(record.sequence_index());
        let Some(&position) = positions.get(index) else {
            continue;
        };
        let before = buffer.glyphs.len();
        if apply_at(
            font,
            record.lookup_list_index(),
            buffer,
            position,
            nesting - 1,
        )
        .is_none()
        {
            continue;
        }
        let (Ok(after), Ok(before)) = (
            isize::try_from(buffer.glyphs.len()),
            isize::try_from(before),
        ) else {
            continue;
        };
        let mut delta = after - before;
        if delta == 0 {
            continue;
        }
        let shifted = isize::try_from(end).ok()? + delta;
        let start = isize::try_from(position).ok()?;
        if shifted < start {
            delta += start - shifted;
            end = position;
        } else {
            end = usize::try_from(shifted).ok()?;
        }
        let next = index + 1;
        let count = positions.len();
        if delta < 0 {
            let room = isize::try_from(next).ok()? - isize::try_from(count).ok()?;
            delta = delta.max(room);
        }
        let mut moved: Vec<usize> = positions.get(..next)?.to_vec();
        if delta > 0 {
            for offset in 1..=delta.unsigned_abs() {
                moved.push(position + offset);
            }
            for kept in positions.get(next..)? {
                moved.push(kept.checked_add_signed(delta)?);
            }
        } else {
            let removed = delta.unsigned_abs();
            for kept in positions.get(next + removed..)? {
                moved.push(kept.checked_add_signed(delta)?);
            }
        }
        positions = moved;
    }
    Some(end)
}

/// Whether `rule` matches with its input starting at `at`.
fn matches_at(rule: &Rule<'_>, glyphs: &[GlyphId], at: usize) -> bool {
    let input_end = at + 1 + rule.input.len();
    if input_end + rule.lookahead.len() > glyphs.len() || rule.backtrack.len() > at {
        return false;
    }
    let input = rule.input.iter().enumerate().all(|(offset, wanted)| {
        glyphs
            .get(at + 1 + offset)
            .is_some_and(|glyph| wanted.accepts(*glyph))
    });
    let backtrack = rule.backtrack.iter().enumerate().all(|(offset, wanted)| {
        glyphs
            .get(at - 1 - offset)
            .is_some_and(|glyph| wanted.accepts(*glyph))
    });
    let lookahead = rule.lookahead.iter().enumerate().all(|(offset, wanted)| {
        glyphs
            .get(input_end + offset)
            .is_some_and(|glyph| wanted.accepts(*glyph))
    });
    input && backtrack && lookahead
}
