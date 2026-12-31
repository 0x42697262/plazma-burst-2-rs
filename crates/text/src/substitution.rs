//! The glyph substitutions `HarfBuzz` applies to a run before its
//! positions: the lookups of the font's substitution table that the
//! default features of a horizontal run name (`rvrn`, in a stage of its
//! own; then `ltra` and `ltrm` in a left to right run, `rtla` and `rtlm`
//! in a right to left one, `rtlm` only on the characters without a mirror
//! in the font, then `ccmp`, `locl`, `rlig`, `calt`, `clig`, `liga` and
//! `rclt`, whose lookups make one stage; with letter spacing Blink turns
//! `liga`, `clig` and `calt` off, `FontFeatureRange::FromFontDescription`),
//! taken from the default language system of the run's script
//! ([`crate::script::Plan`]), each stage's lookups applied in index order,
//! each lookup over the whole run from its first glyph (`apply_forward`):
//! at each glyph its lookup's flags keep, its subtables are tried in order
//! and the first that applies moves past what it wrote. A ligature's or a
//! context's glyphs are matched over the glyphs the lookup skips
//! ([`crate::layout`]: its flags' classes, and the default ignorables), and
//! a glyph a substitution writes is no longer a default ignorable.
//!
//! A run of the Arabic script takes the Arabic shaper's stages
//! ([`crate::arabic`] gives each letter its form).
//!
//! # Incomplete
//! The shapers of the other complex scripts are not ported (Syriac,
//! N'Ko, Mongolian and the other scripts `HarfBuzz` shapes as Arabic, the
//! Indic, Khmer, Myanmar, Hangul, Thai and Hebrew shapers), nor the
//! Arabic shaper's fallback forms for a font without the forms' features
//! (`arabic_fallback_shape`) and its stretching (`stch`), and none of
//! the fonts has a reverse chained lookup (type 8).
//!
//! Ligatures keep `HarfBuzz`'s ligature properties, which the mark
//! attachments read ([`crate::positioning`]): a ligature of more than a
//! base and its marks takes a new ligature id and its components' count,
//! the marks it passes over the component they belong to; the parts of a
//! multiple substitution their component; an input glyph of a ligature
//! or a context must not belong to another ligature's component than the
//! first one's (`match_input`).
use crate::layout::{BASE_GLYPH, Context, Entry, LIGATURE, MARK, Mask, Table, glyph_properties};
use crate::script::{Direction, Plan, Shaper};
use skrifa::raw::tables::gsub::{SubstitutionLookup, SubstitutionSubtables};
use skrifa::raw::tables::layout::{
    ChainedSequenceContext, ClassDef, CoverageTable, SequenceContext, SequenceLookupRecord,
};
use skrifa::raw::{FontRef, TableProvider};
use skrifa::{GlyphId, Tag};

/// A feature of a stage: its tag, the glyphs it applies to and whether
/// its lookups skip zero width joiners (`F_MANUAL_ZWJ` where not).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Feature {
    /// The tag.
    tag: Tag,
    /// The glyphs it applies to.
    mask: Mask,
    /// Whether its lookups skip zero width joiners (`auto_zwj`).
    is_auto_joiner: bool,
}

impl Feature {
    /// A global feature that skips zero width joiners.
    const fn global(tag: [u8; 4]) -> Self {
        Self {
            tag: Tag::new(&tag),
            mask: Mask::Global,
            is_auto_joiner: true,
        }
    }

    /// A global feature that keeps zero width joiners (`F_MANUAL_ZWJ`).
    const fn manual(tag: [u8; 4]) -> Self {
        Self {
            tag: Tag::new(&tag),
            mask: Mask::Global,
            is_auto_joiner: false,
        }
    }
}

/// The default shaper's features after `rvrn`, in one stage, past the
/// direction's: `ccmp`, `locl`, `rlig`, `calt`, `clig`, `liga`, `rclt`.
const DEFAULT_FEATURES: [Feature; 7] = [
    Feature::global(*b"ccmp"),
    Feature::global(*b"locl"),
    Feature::global(*b"rlig"),
    Feature::global(*b"calt"),
    Feature::global(*b"clig"),
    Feature::global(*b"liga"),
    Feature::global(*b"rclt"),
];

/// The features letter spacing turns off.
const SPACED_OFF: [Tag; 3] = [Tag::new(b"liga"), Tag::new(b"clig"), Tag::new(b"calt")];

/// How deep a contextual lookup may call others (`HB_MAX_NESTING_LEVEL`).
const MAXIMUM_NESTING: u8 = 64;

/// The stages of the plan's substitutions (`hb_ot_shape_collect_features`
/// and the shaper's `collect_features`): `rvrn` alone; the direction's
/// features (`ltra` and `ltrm`, or `rtla` and `rtlm` on the glyphs it
/// marks); then for the default shaper one stage of [`DEFAULT_FEATURES`],
/// for the Arabic shaper (`collect_features_arabic`) `stch` with the
/// direction's, `ccmp` and `locl`, each form's feature on the glyphs of
/// that form, `rlig`, `calt`, then `liga`, `clig`, `mset` and `rclt`, the
/// Arabic shaper's keeping zero width joiners; less the features letter
/// spacing turns off where `is_spaced`.
fn stages(plan: &Plan, is_spaced: bool) -> Vec<Vec<Feature>> {
    let direction = match plan.target {
        Direction::LeftToRight => [Feature::global(*b"ltra"), Feature::global(*b"ltrm")],
        Direction::RightToLeft => [
            Feature::global(*b"rtla"),
            Feature {
                tag: Tag::new(b"rtlm"),
                mask: Mask::Mirroring,
                is_auto_joiner: true,
            },
        ],
    };
    let mut stages = vec![vec![Feature::global(*b"rvrn")]];
    match plan.shaper {
        Shaper::Default => {
            let mut stage = direction.to_vec();
            stage.extend(DEFAULT_FEATURES);
            stages.push(stage);
        }
        Shaper::Arabic => {
            let mut stage = direction.to_vec();
            stage.push(Feature::global(*b"stch"));
            stages.push(stage);
            stages.push(vec![Feature::manual(*b"ccmp"), Feature::manual(*b"locl")]);
            for (form, tag) in crate::arabic::FORM_FEATURES {
                stages.push(vec![Feature {
                    tag,
                    mask: Mask::Form(form),
                    is_auto_joiner: false,
                }]);
            }
            stages.push(vec![Feature::manual(*b"rlig")]);
            stages.push(vec![Feature::manual(*b"calt")]);
            stages.push(vec![
                Feature::manual(*b"liga"),
                Feature::manual(*b"clig"),
                Feature::manual(*b"mset"),
                Feature::global(*b"rclt"),
            ]);
        }
    }
    for stage in &mut stages {
        stage.retain(|feature| !(is_spaced && SPACED_OFF.contains(&feature.tag)));
    }
    stages
}

/// A lookup of a stage, with the masks of the features that name it
/// joined and their skipping of zero width joiners met
/// (`hb_ot_map_builder_t::compile`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StageLookup {
    /// The lookup's index.
    index: u16,
    /// The glyphs it applies to, as bits of [`Mask`].
    mask: u32,
    /// Whether it skips zero width joiners.
    is_auto_joiner: bool,
}

/// `entries`, a run's glyphs in logical order, with the font's
/// substitutions of `plan` applied; `is_spaced` where the text has
/// letter spacing.
pub(crate) fn substitute(
    font: &FontRef<'_>,
    plan: &Plan,
    entries: &mut Vec<Entry>,
    is_spaced: bool,
) {
    let mut serial = 0_u32;
    for stage in stages(plan, is_spaced) {
        for lookup in stage_lookups(font, plan, &stage) {
            let Some(found) = lookup_of(font, lookup.index) else {
                continue;
            };
            let context = Context {
                font,
                table: Table::Substitution,
                properties: lookup_properties(&found),
                is_auto_joiner: lookup.is_auto_joiner,
                mask: lookup.mask,
            };
            let mut at = 0;
            while let Some(entry) = entries.get(at) {
                let applies = context.has_mask(entry) && context.keeps(entry);
                let next = if applies {
                    apply_at(
                        &context,
                        lookup.index,
                        (entries, &mut serial),
                        at,
                        MAXIMUM_NESTING,
                    )
                } else {
                    None
                };
                at = next.unwrap_or(at + 1);
            }
        }
    }
}

/// `lookup_props`: a lookup's flags, with its mark filtering set above
/// them where it has one.
fn lookup_properties(lookup: &SubstitutionLookup<'_>) -> u32 {
    let flags = u32::from(lookup.lookup_flag().to_bits());
    let set = lookup.mark_filtering_set().map_or(0, u32::from);
    flags | set.wrapping_shl(16)
}

/// The sorted lookups `features` name in the default language system of
/// the plan's script.
fn stage_lookups(font: &FontRef<'_>, plan: &Plan, features: &[Feature]) -> Vec<StageLookup> {
    let Ok(gsub) = font.gsub() else {
        return Vec::new();
    };
    let (Ok(scripts), Ok(list)) = (gsub.script_list(), gsub.feature_list()) else {
        return Vec::new();
    };
    let Some(language) = plan.language(&scripts) else {
        return Vec::new();
    };
    let mut lookups: Vec<StageLookup> = Vec::new();
    for index in language.feature_indices() {
        let Some(record) = list.feature_records().get(usize::from(index.get())) else {
            continue;
        };
        let Some(feature) = features
            .iter()
            .find(|feature| feature.tag == record.feature_tag())
        else {
            continue;
        };
        let Ok(table) = record.feature(list.offset_data()) else {
            continue;
        };
        for lookup in table.lookup_list_indices() {
            let index = lookup.get();
            match lookups.iter_mut().find(|found| found.index == index) {
                Some(found) => {
                    found.mask |= feature.mask.bit();
                    found.is_auto_joiner &= feature.is_auto_joiner;
                }
                None => lookups.push(StageLookup {
                    index,
                    mask: feature.mask.bit(),
                    is_auto_joiner: feature.is_auto_joiner,
                }),
            }
        }
    }
    lookups.sort_unstable_by_key(|lookup| lookup.index);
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

/// `entry` with `glyph` written by a substitution.
fn substituted(entry: Entry, glyph: GlyphId) -> Entry {
    Entry {
        glyph,
        is_substituted: true,
        ..entry
    }
}

/// Lookup `index` applied once at `at`, with the flags of `context` but
/// for its own: the first subtable that applies writes, and the position
/// after what it wrote is given; `None` where none applies.
fn apply_at(
    context: &Context<'_>,
    index: u16,
    (entries, serial): (&mut Vec<Entry>, &mut u32),
    at: usize,
    nesting: u8,
) -> Option<usize> {
    let font = context.font;
    let lookup = lookup_of(font, index)?;
    let context = Context {
        properties: lookup_properties(&lookup),
        ..*context
    };
    let entry = *entries.get(at)?;
    let glyph = entry.glyph;
    match lookup.subtables().ok()? {
        SubstitutionSubtables::Single(subtables) => {
            for subtable in subtables.iter().filter_map(Result::ok) {
                if let Some(replaced) = single(&subtable, glyph) {
                    *entries.get_mut(at)? = substituted(entry, replaced);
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
                let glyphs = sequence.substitute_glyph_ids();
                if glyphs.len() == 1 {
                    let only = glyphs.first()?;
                    *entries.get_mut(at)? = substituted(entry, GlyphId::from(only.get()));
                    return Some(at + 1);
                }
                let is_ligature = glyph_properties(font, &entry) & LIGATURE != 0;
                let ligature_id = entry.ligature_id();
                let written: Vec<Entry> = glyphs
                    .iter()
                    .zip(0_u8..)
                    .map(|(id, component)| {
                        let mut part = substituted(entry, GlyphId::from(id.get()));
                        if ligature_id == 0 {
                            part.set_ligature_mark(0, component);
                        }
                        part.is_multiplied = true;
                        if is_ligature {
                            part.class_guess = Some(BASE_GLYPH);
                        }
                        part
                    })
                    .collect();
                let count = written.len();
                entries.splice(at..=at, written);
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
                *entries.get_mut(at)? = substituted(entry, GlyphId::from(first.get()));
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
                    let wanted: Vec<Match<'_>> = ligature
                        .component_glyph_ids()
                        .iter()
                        .map(|component| Match::Glyph(GlyphId::from(component.get())))
                        .collect();
                    let Some((positions, components)) = match_input(&context, entries, at, &wanted)
                    else {
                        continue;
                    };
                    return ligate(
                        font,
                        (entries, serial),
                        &positions,
                        (GlyphId::from(ligature.ligature_glyph()), components),
                    );
                }
            }
            None
        }
        SubstitutionSubtables::Contextual(subtables) => {
            for subtable in subtables.iter().filter_map(Result::ok) {
                let rules = context_rules(&subtable, glyph);
                if let Some(end) = apply_rules(&context, &rules, (entries, serial), at, nesting) {
                    return Some(end);
                }
            }
            None
        }
        SubstitutionSubtables::ChainContextual(subtables) => {
            for subtable in subtables.iter().filter_map(Result::ok) {
                let rules = chain_rules(&subtable, glyph);
                if let Some(end) = apply_rules(&context, &rules, (entries, serial), at, nesting) {
                    return Some(end);
                }
            }
            None
        }
        SubstitutionSubtables::Reverse(_) | SubstitutionSubtables::EmptyExtension => None,
    }
}

/// `match_input`: the positions of the input's glyphs from `at` (the
/// first glyph, then each of `wanted` found over the glyphs the lookup
/// skips, as its input iterator finds them, not as a context's), and the
/// components they hold (`total_component_count`); `None` where one is
/// not found, or where a component belongs to another ligature's
/// component than the first glyph's (unless the first glyph's ligature
/// is a glyph the lookup skips).
pub(crate) fn match_input(
    context: &Context<'_>,
    entries: &[Entry],
    at: usize,
    wanted: &[Match<'_>],
) -> Option<(Vec<usize>, u8)> {
    let first = entries.get(at)?;
    let font = context.font;
    let mut positions = vec![at];
    let mut current = at;
    let mut total: u8 = 0;
    let first_id = first.ligature_id();
    let first_component = first.ligature_component();
    let mut may_skip_base: Option<bool> = None;
    for component in wanted {
        let accepts = |glyph: GlyphId| component.accepts(glyph);
        current = context.next(entries, current, false, Some(&accepts))?;
        positions.push(current);
        let found = entries.get(current)?;
        let this_id = found.ligature_id();
        let this_component = found.ligature_component();
        if first_id != 0 && first_component != 0 {
            if first_id != this_id || first_component != this_component {
                let skips = *may_skip_base.get_or_insert_with(|| {
                    let before = entries.get(..at).unwrap_or_default();
                    let base = before
                        .iter()
                        .rev()
                        .take_while(|entry| entry.ligature_id() == first_id)
                        .find(|entry| entry.ligature_component() == 0);
                    base.is_some_and(|entry| context.skips_surely(entry, false))
                });
                if !skips {
                    return None;
                }
            }
        } else if this_id != 0 && this_component != 0 && this_id != first_id {
            return None;
        }
        total = total.wrapping_add(found.components_in_ligation(glyph_properties(font, found)));
    }
    total = total.wrapping_add(first.ligature_components(glyph_properties(font, first)));
    Some((positions, total))
}

/// `_hb_allocate_lig_id`: the buffer's next serial in three bits, never
/// 0.
fn allocate_ligature_id(serial: &mut u32) -> u8 {
    loop {
        let next = *serial;
        *serial = serial.wrapping_add(1);
        let id = u8::try_from(next & 0x07).unwrap_or_default();
        if id != 0 {
            return id;
        }
    }
}

/// `ligate_input`: the ligature glyph in place of the first component,
/// the other components removed and the glyphs skipped between them kept
/// after it, every glyph of the match taking the smallest cluster of the
/// match (`merge_clusters`); the position after the match.
///
/// Where the components are not a base with marks nor marks alone, the
/// ligature takes a new ligature id and `components` components (a mark
/// character's ligature counts as a letter), and each mark skipped
/// between the components, then each mark after the match that belonged
/// to the last component's ligature, is given that id and the component
/// it now belongs to. The ligature is ligated (`LIGATED`, no longer
/// `MULTIPLIED`) and, a ligature of components that are not a base with
/// marks nor marks alone, guessed a ligature.
fn ligate(
    font: &FontRef<'_>,
    (entries, serial): (&mut Vec<Entry>, &mut u32),
    positions: &[usize],
    (ligature, components): (GlyphId, u8),
) -> Option<usize> {
    let start = *positions.first()?;
    let end = positions.last()? + 1;
    let cluster = entries
        .get(start..end)?
        .iter()
        .map(|entry| entry.cluster)
        .min()?;
    for entry in entries.get_mut(start..end)? {
        entry.cluster = cluster;
    }
    let properties = |entry: &Entry| glyph_properties(font, entry);
    let first = *entries.get(start)?;
    let mut is_base_ligature = properties(&first) & BASE_GLYPH != 0;
    let mut is_mark_ligature = properties(&first) & MARK != 0;
    for position in positions.iter().skip(1) {
        if properties(entries.get(*position)?) & MARK == 0 {
            is_base_ligature = false;
            is_mark_ligature = false;
            break;
        }
    }
    let is_ligature = !is_base_ligature && !is_mark_ligature;
    let id = if is_ligature {
        allocate_ligature_id(serial)
    } else {
        0
    };
    let mut last_id = first.ligature_id();
    let mut last_components = first.ligature_components(properties(&first));
    let mut so_far = last_components;
    let mut written = substituted(first, ligature);
    if is_ligature {
        written.set_ligature(id, components);
        written.is_mark_character = false;
        written.class_guess = Some(LIGATURE);
    }
    written.is_ligated = true;
    written.is_multiplied = false;
    let mut kept = vec![written];
    let mut cursor = start + 1;
    for position in positions.iter().skip(1) {
        while cursor < *position {
            let mut skipped = *entries.get(cursor)?;
            if is_ligature {
                let mut this_component = skipped.ligature_component();
                if this_component == 0 {
                    this_component = last_components;
                }
                let component = so_far
                    .wrapping_sub(last_components)
                    .wrapping_add(this_component.min(last_components));
                skipped.set_ligature_mark(id, component);
            }
            kept.push(skipped);
            cursor += 1;
        }
        let component = entries.get(*position)?;
        last_id = component.ligature_id();
        last_components = component.components_in_ligation(properties(component));
        so_far = so_far.wrapping_add(last_components);
        cursor += 1;
    }
    let count = kept.len();
    entries.splice(start..end, kept);
    if !is_mark_ligature && last_id != 0 {
        for entry in entries.get_mut(start + count..)? {
            if entry.ligature_id() != last_id {
                break;
            }
            let this_component = entry.ligature_component();
            if this_component == 0 {
                break;
            }
            let component = so_far
                .wrapping_sub(last_components)
                .wrapping_add(this_component.min(last_components));
            entry.set_ligature_mark(id, component);
        }
    }
    Some(start + count)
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
pub(crate) enum Match<'font> {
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
pub(crate) struct Rule<'font> {
    /// The backtrack, nearest first.
    backtrack: Vec<Match<'font>>,
    /// The input after its first glyph.
    input: Vec<Match<'font>>,
    /// The lookahead.
    lookahead: Vec<Match<'font>>,
    /// The lookups applied where it matches.
    pub(crate) records: Vec<SequenceLookupRecord>,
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
pub(crate) fn chain_rules<'font>(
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
pub(crate) fn context_rules<'font>(
    subtable: &SequenceContext<'font>,
    glyph: GlyphId,
) -> Vec<Rule<'font>> {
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
    context: &Context<'_>,
    rules: &[Rule<'_>],
    (entries, serial): (&mut Vec<Entry>, &mut u32),
    at: usize,
    nesting: u8,
) -> Option<usize> {
    let (rule, mut positions) = rules
        .iter()
        .find_map(|rule| matches_at(context, rule, entries, at).map(|found| (rule, found)))?;
    let mut end = positions.last()? + 1;
    if nesting == 0 {
        return Some(end);
    }
    for record in &rule.records {
        let index = usize::from(record.sequence_index());
        let Some(&position) = positions.get(index) else {
            continue;
        };
        if position >= entries.len() {
            continue;
        }
        let before = entries.len();
        if apply_at(
            context,
            record.lookup_list_index(),
            (entries, serial),
            position,
            nesting - 1,
        )
        .is_none()
        {
            continue;
        }
        let (Ok(after), Ok(before)) = (isize::try_from(entries.len()), isize::try_from(before))
        else {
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

/// The positions of the input of `rule` where it matches at `at`
/// (`match_input`, then `match_lookahead` from its last glyph and
/// `match_backtrack` from `at`, each over the glyphs the lookup skips in
/// a context); `None` where it does not.
pub(crate) fn matches_at(
    context: &Context<'_>,
    rule: &Rule<'_>,
    entries: &[Entry],
    at: usize,
) -> Option<Vec<usize>> {
    let (positions, _) = match_input(context, entries, at, &rule.input)?;
    let mut current = *positions.last()?;
    for wanted in &rule.lookahead {
        let accepts = |glyph: GlyphId| wanted.accepts(glyph);
        current = context.next(entries, current, true, Some(&accepts))?;
    }
    let mut current = at;
    for wanted in &rule.backtrack {
        let accepts = |glyph: GlyphId| wanted.accepts(glyph);
        current = context.previous(entries, current, true, Some(&accepts))?;
    }
    Some(positions)
}
