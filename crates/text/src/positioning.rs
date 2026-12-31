//! The glyph positions `HarfBuzz` applies to a run after its advances
//! (`hb_ot_position_plan`): the lookups of the font's positioning table
//! that the default features of a horizontal run name (`abvm`, `blwm`,
//! `mark` and `mkmk`, which keep zero width joiners, `curs`, `dist` and
//! `kern`), taken from the default language system of the run's script,
//! applied in index order, each over the whole run from its first glyph
//! (`apply_forward`): at each glyph its lookup's flags keep, its
//! subtables are tried in order and the first that applies moves on.
//!
//! The lookups ported: single and pair adjustments (their placements and
//! advances, each value of the font's units scaled by `em_scale`),
//! cursive attachment (the glyph's entry anchor joined to the exit
//! anchor of the glyph before it, the main direction's advances cut to
//! the anchors, the cross direction's offset chained from child to
//! parent as the lookup's `RightToLeft` flag says), mark to base, mark to
//! ligature and mark to mark attachment (the mark placed so that its
//! anchor meets its base's, its base found backwards over the marks with
//! the cache of the last base found, `last_base`), and the contexts and
//! chained contexts that call them. An anchor is its coordinates scaled
//! in floating point (`em_fscale`): the browser's font has no pixels per
//! em set and no variations, so neither anchor points nor device tables
//! move it. [`finish_offsets`] then adds to each attached glyph the
//! offsets of what it is attached to (`propagate_attachment_offsets`).
use crate::layout::{
    ATTACH_CURSIVE, ATTACH_MARK, Context, Entry, IGNORE_FLAGS, MARK, Mask, RIGHT_TO_LEFT, Step,
    Table, glyph_properties,
};
use crate::script::{Direction, Plan};
use crate::substitution::{Rule, chain_rules, context_rules, matches_at};
use skrifa::raw::tables::gpos::ValueRecord;
use skrifa::raw::tables::gpos::{
    AnchorTable, CursivePosFormat1, MarkBasePosFormat1, MarkLigPosFormat1, MarkMarkPosFormat1,
    PairPos, PositionLookup, PositionSubtables, SinglePos,
};
use skrifa::raw::{FontRef, TableProvider};
use skrifa::{GlyphId, Tag};

/// The positioning features of a horizontal run (`common_features` and
/// `horizontal_features`), each with whether it skips zero width joiners
/// (`mark` and `mkmk` keep them, `F_MANUAL_JOINERS`).
const FEATURES: [(Tag, bool); 7] = [
    (Tag::new(b"abvm"), true),
    (Tag::new(b"blwm"), true),
    (Tag::new(b"mark"), false),
    (Tag::new(b"mkmk"), false),
    (Tag::new(b"curs"), true),
    (Tag::new(b"dist"), true),
    (Tag::new(b"kern"), true),
];

/// How deep a contextual lookup may call others (`HB_MAX_NESTING_LEVEL`).
const MAXIMUM_NESTING: u8 = 64;

/// The font's scale at the size: `x_mult`, `(scale << 16) / upem`, for
/// the values of adjustments (`em_scale`), and `x_multf`,
/// `scale / upem` in single precision, for anchors (`em_fscale`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Scale {
    /// `x_mult`.
    pub(crate) whole: i64,
    /// `x_multf`.
    pub(crate) float: f32,
}

/// The base a mark lookup found last (`last_base`) and up to where it
/// looked (`last_base_until`), kept over one lookup's pass over the run.
#[derive(Debug, Clone, Copy, Default)]
struct BaseCache {
    /// `last_base`, `None` for -1.
    base: Option<usize>,
    /// `last_base_until`.
    until: usize,
}

/// What a lookup is applied with.
struct Apply<'context, 'font> {
    /// The lookup's skipping.
    context: Context<'font>,
    /// The run's direction.
    direction: Direction,
    /// The font's scale.
    scale: Scale,
    /// The mark lookups' base cache.
    cache: &'context mut BaseCache,
}

/// `entries`, a run's glyphs in logical order with their advances, with
/// the font's positioning lookups of `plan` applied.
pub(crate) fn position(font: &FontRef<'_>, plan: &Plan, entries: &mut [Entry], scale: Scale) {
    for (index, is_auto_joiner) in lookups(font, plan) {
        let Some(lookup) = lookup_of(font, index) else {
            continue;
        };
        let context = Context {
            font,
            table: Table::Positioning,
            properties: lookup_properties(&lookup),
            is_auto_joiner,
            mask: Mask::Global.bit(),
        };
        let mut cache = BaseCache::default();
        let mut at = 0;
        while let Some(entry) = entries.get(at) {
            let applies = context.has_mask(entry) && context.keeps(entry);
            let next = if applies {
                let mut apply = Apply {
                    context,
                    direction: plan.shaped,
                    scale,
                    cache: &mut cache,
                };
                apply.lookup_at(index, entries, at, MAXIMUM_NESTING)
            } else {
                None
            };
            at = next.unwrap_or(at + 1);
        }
    }
}

/// The sorted lookups the positioning features name in the default
/// language system of the plan's script, each with whether all its
/// features skip zero width joiners.
fn lookups(font: &FontRef<'_>, plan: &Plan) -> Vec<(u16, bool)> {
    let Ok(gpos) = font.gpos() else {
        return Vec::new();
    };
    let (Ok(scripts), Ok(list)) = (gpos.script_list(), gpos.feature_list()) else {
        return Vec::new();
    };
    let Some(language) = plan.language(&scripts) else {
        return Vec::new();
    };
    let mut found: Vec<(u16, bool)> = Vec::new();
    for index in language.feature_indices() {
        let Some(record) = list.feature_records().get(usize::from(index.get())) else {
            continue;
        };
        let Some((_, is_auto_joiner)) = FEATURES
            .iter()
            .find(|(tag, _)| *tag == record.feature_tag())
        else {
            continue;
        };
        let Ok(table) = record.feature(list.offset_data()) else {
            continue;
        };
        for lookup in table.lookup_list_indices() {
            let index = lookup.get();
            match found.iter_mut().find(|(kept, _)| *kept == index) {
                Some((_, joiner)) => *joiner &= *is_auto_joiner,
                None => found.push((index, *is_auto_joiner)),
            }
        }
    }
    found.sort_unstable_by_key(|(index, _)| *index);
    found
}

/// The lookup of index `index`.
fn lookup_of<'font>(font: &FontRef<'font>, index: u16) -> Option<PositionLookup<'font>> {
    font.gpos()
        .ok()?
        .lookup_list()
        .ok()?
        .lookups()
        .get(usize::from(index))
        .ok()
}

/// `lookup_props`: a lookup's flags, with its mark filtering set above
/// them where it has one.
fn lookup_properties(lookup: &PositionLookup<'_>) -> u32 {
    let flags = u32::from(lookup.lookup_flag().to_bits());
    let set = lookup.mark_filtering_set().map_or(0, u32::from);
    flags | set.wrapping_shl(16)
}

/// `em_mult`: a value of the font's units in 16.16 positions.
fn em_scale(value: i16, scale: Scale) -> i32 {
    i32::try_from((i64::from(value) * scale.whole + 32_768) >> 16).unwrap_or_default()
}

/// `(hb_position_t) roundf(value)`.
fn round_float(value: f32) -> i32 {
    num_traits::ToPrimitive::to_i32(&value.round()).unwrap_or_default()
}

/// An anchor's coordinates scaled (`em_fscale_x`, `em_fscale_y`).
fn anchor_point(anchor: &AnchorTable<'_>, scale: Scale) -> (f32, f32) {
    let (horizontal, vertical) = match anchor {
        AnchorTable::Format1(format) => (format.x_coordinate(), format.y_coordinate()),
        AnchorTable::Format2(format) => (format.x_coordinate(), format.y_coordinate()),
        AnchorTable::Format3(format) => (format.x_coordinate(), format.y_coordinate()),
    };
    (
        f32::from(horizontal) * scale.float,
        f32::from(vertical) * scale.float,
    )
}

/// `ValueFormat::apply_value` of `record` to `entry` in a horizontal run:
/// the placements to its offsets, the horizontal advance to its advance;
/// the vertical advance is not applied.
fn apply_value(record: &ValueRecord, entry: &mut Entry, scale: Scale) {
    if let Some(value) = record.x_placement() {
        entry.horizontal_offset = entry
            .horizontal_offset
            .saturating_add(em_scale(value, scale));
    }
    if let Some(value) = record.y_placement() {
        entry.vertical_offset = entry.vertical_offset.saturating_add(em_scale(value, scale));
    }
    if let Some(value) = record.x_advance() {
        entry.advance = entry.advance.saturating_add(em_scale(value, scale));
    }
}

impl Apply<'_, '_> {
    /// Lookup `index` applied once at `at`, with its own flags: the first
    /// subtable that applies positions, and the position it moves to is
    /// given; `None` where none applies.
    fn lookup_at(
        &mut self,
        index: u16,
        entries: &mut [Entry],
        at: usize,
        nesting: u8,
    ) -> Option<usize> {
        let font = self.context.font;
        let lookup = lookup_of(font, index)?;
        let saved = self.context.properties;
        self.context.properties = lookup_properties(&lookup);
        let applied = self.subtables_at(&lookup, entries, at, nesting);
        self.context.properties = saved;
        applied
    }

    /// The first of the lookup's subtables that applies at `at`.
    fn subtables_at(
        &mut self,
        lookup: &PositionLookup<'_>,
        entries: &mut [Entry],
        at: usize,
        nesting: u8,
    ) -> Option<usize> {
        let glyph = entries.get(at)?.glyph;
        match lookup.subtables().ok()? {
            PositionSubtables::Single(subtables) => subtables
                .iter()
                .filter_map(Result::ok)
                .find_map(|subtable| self.single(&subtable, entries, at)),
            PositionSubtables::Pair(subtables) => subtables
                .iter()
                .filter_map(Result::ok)
                .find_map(|subtable| self.pair(&subtable, entries, at)),
            PositionSubtables::Cursive(subtables) => subtables
                .iter()
                .filter_map(Result::ok)
                .find_map(|subtable| self.cursive(&subtable, entries, at)),
            PositionSubtables::MarkToBase(subtables) => subtables
                .iter()
                .filter_map(Result::ok)
                .find_map(|subtable| self.mark_to_base(&subtable, entries, at)),
            PositionSubtables::MarkToLig(subtables) => subtables
                .iter()
                .filter_map(Result::ok)
                .find_map(|subtable| self.mark_to_ligature(&subtable, entries, at)),
            PositionSubtables::MarkToMark(subtables) => subtables
                .iter()
                .filter_map(Result::ok)
                .find_map(|subtable| self.mark_to_mark(&subtable, entries, at)),
            PositionSubtables::Contextual(subtables) => {
                for subtable in subtables.iter().filter_map(Result::ok) {
                    let rules = context_rules(&subtable, glyph);
                    if let Some(end) = self.rules(&rules, entries, at, nesting) {
                        return Some(end);
                    }
                }
                None
            }
            PositionSubtables::ChainContextual(subtables) => {
                for subtable in subtables.iter().filter_map(Result::ok) {
                    let rules = chain_rules(&subtable, glyph);
                    if let Some(end) = self.rules(&rules, entries, at, nesting) {
                        return Some(end);
                    }
                }
                None
            }
            PositionSubtables::EmptyExtension => None,
        }
    }

    /// `SinglePosFormat1` and `SinglePosFormat2::apply`.
    fn single(&self, subtable: &SinglePos<'_>, entries: &mut [Entry], at: usize) -> Option<usize> {
        let entry = entries.get_mut(at)?;
        let record = match subtable {
            SinglePos::Format1(format) => {
                format.coverage().ok()?.get(entry.glyph)?;
                format.value_record()
            }
            SinglePos::Format2(format) => {
                let covered = format.coverage().ok()?.get(entry.glyph)?;
                format.value_records().get(usize::from(covered)).ok()?
            }
        };
        apply_value(&record, entry, self.scale);
        Some(at + 1)
    }

    /// `PairPosFormat1` and `PairPosFormat2::apply`: the next glyph the
    /// lookup does not skip is the pair's second; both take their values,
    /// and the lookup moves to the second, or past it where the second
    /// value format is not empty.
    fn pair(&self, subtable: &PairPos<'_>, entries: &mut [Entry], at: usize) -> Option<usize> {
        let first = entries.get(at)?.glyph;
        let second = self.context.next(entries, at, false, None)?;
        let second_glyph = entries.get(second)?.glyph;
        let (first_record, second_record, has_second) = match subtable {
            PairPos::Format1(format) => {
                let covered = format.coverage().ok()?.get(first)?;
                let set = format.pair_sets().get(usize::from(covered)).ok()?;
                let record = set
                    .pair_value_records()
                    .iter()
                    .filter_map(Result::ok)
                    .find(|record| GlyphId::from(record.second_glyph()) == second_glyph)?;
                (
                    record.value_record1().clone(),
                    record.value_record2().clone(),
                    !format.value_format2().is_empty(),
                )
            }
            PairPos::Format2(format) => {
                format.coverage().ok()?.get(first)?;
                let first_class = format.class_def1().ok()?.get(first);
                let second_class = format.class_def2().ok()?.get(second_glyph);
                if first_class >= format.class1_count() || second_class >= format.class2_count() {
                    return None;
                }
                let row = format.class1_records().get(usize::from(first_class)).ok()?;
                let cell = row.class2_records().get(usize::from(second_class)).ok()?;
                (
                    cell.value_record1().clone(),
                    cell.value_record2().clone(),
                    !format.value_format2().is_empty(),
                )
            }
        };
        apply_value(&first_record, entries.get_mut(at)?, self.scale);
        apply_value(&second_record, entries.get_mut(second)?, self.scale);
        if has_second {
            Some(second + 1)
        } else {
            Some(second)
        }
    }

    /// `CursivePosFormat1::apply`: the glyph's entry anchor joined to the
    /// exit anchor of the glyph before it the lookup does not skip.
    fn cursive(
        &self,
        subtable: &CursivePosFormat1<'_>,
        entries: &mut [Entry],
        at: usize,
    ) -> Option<usize> {
        let data = subtable.offset_data();
        let records = subtable.entry_exit_record();
        let this_index = subtable.coverage().ok()?.get(entries.get(at)?.glyph)?;
        let this_record = records.get(usize::from(this_index))?;
        let entry_anchor = this_record.entry_anchor(data)?.ok()?;
        let previous = self.context.previous(entries, at, false, None)?;
        let previous_index = subtable
            .coverage()
            .ok()?
            .get(entries.get(previous)?.glyph)?;
        let previous_record = records.get(usize::from(previous_index))?;
        let exit_anchor = previous_record.exit_anchor(data)?.ok()?;
        let (exit_x, exit_y) = anchor_point(&exit_anchor, self.scale);
        let (entry_x, entry_y) = anchor_point(&entry_anchor, self.scale);
        let (first, second) = (previous, at);
        match self.direction {
            Direction::LeftToRight => {
                let left = entries.get_mut(first)?;
                left.advance = round_float(exit_x).saturating_add(left.horizontal_offset);
                let right = entries.get_mut(second)?;
                let moved = round_float(entry_x).saturating_add(right.horizontal_offset);
                right.advance = right.advance.saturating_sub(moved);
                right.horizontal_offset = right.horizontal_offset.saturating_sub(moved);
            }
            Direction::RightToLeft => {
                let left = entries.get_mut(first)?;
                let moved = round_float(exit_x).saturating_add(left.horizontal_offset);
                left.advance = left.advance.saturating_sub(moved);
                left.horizontal_offset = left.horizontal_offset.saturating_sub(moved);
                let right = entries.get_mut(second)?;
                right.advance = round_float(entry_x).saturating_add(right.horizontal_offset);
            }
        }
        let mut child = first;
        let mut parent = second;
        let mut vertical_offset = round_float(entry_y - exit_y);
        let flags = u16::try_from(self.context.properties & 0xFFFF).unwrap_or_default();
        if flags & RIGHT_TO_LEFT == 0 {
            std::mem::swap(&mut child, &mut parent);
            vertical_offset = vertical_offset.saturating_neg();
        }
        reverse_cursive_minor_offset(entries, child, parent, 0);
        let chain = i16::try_from(i64::try_from(parent).ok()? - i64::try_from(child).ok()?);
        let Some(attached) = entries.get_mut(child) else {
            return Some(at + 1);
        };
        let Ok(chain) = chain else {
            attached.attach_chain = 0;
            return Some(at + 1);
        };
        attached.attach_chain = chain;
        attached.attach_type = ATTACH_CURSIVE;
        attached.vertical_offset = vertical_offset;
        let parent_chain = entries.get(parent)?.attach_chain;
        if parent_chain == chain.saturating_neg() {
            let separated = entries.get_mut(parent)?;
            separated.attach_chain = 0;
            separated.vertical_offset = 0;
        }
        Some(at + 1)
    }

    /// The base a mark at `at` attaches to, found backwards over the marks
    /// with the cache of the last base (`MarkBasePosFormat1::apply` and
    /// `MarkLigPosFormat1::apply`): a glyph that is a later part of a
    /// multiple substitution is passed over unless `is_covered` covers
    /// it.
    fn find_base(
        &mut self,
        entries: &[Entry],
        at: usize,
        accept: &dyn Fn(&[Entry], usize) -> bool,
        is_covered: &dyn Fn(GlyphId) -> bool,
    ) -> Option<usize> {
        let marks_skipped = Context {
            properties: u32::from(MARK),
            ..self.context
        };
        if self.cache.until > at {
            self.cache.until = 0;
            self.cache.base = None;
        }
        let mut place = at;
        while place > self.cache.until {
            let candidate = entries.get(place - 1)?;
            let mut step = marks_skipped.step(candidate, false, None);
            if step == Step::Match && !accept(entries, place - 1) && !is_covered(candidate.glyph) {
                step = Step::Skip;
            }
            if step == Step::Match {
                self.cache.base = Some(place - 1);
                break;
            }
            place -= 1;
        }
        self.cache.until = at;
        self.cache.base
    }

    /// `MarkBasePosFormat1::apply`.
    fn mark_to_base(
        &mut self,
        subtable: &MarkBasePosFormat1<'_>,
        entries: &mut [Entry],
        at: usize,
    ) -> Option<usize> {
        let font = self.context.font;
        let mark_index = subtable.mark_coverage().ok()?.get(entries.get(at)?.glyph)?;
        let bases = subtable.base_coverage().ok()?;
        let accept = |entries: &[Entry], place: usize| accepts_base(font, entries, place);
        let covered = |glyph: GlyphId| bases.get(glyph).is_some();
        let base = self.find_base(entries, at, &accept, &covered)?;
        let base_index = bases.get(entries.get(base)?.glyph)?;
        let array = subtable.base_array().ok()?;
        let record = array.base_records().get(usize::from(base_index)).ok()?;
        let anchors = record.base_anchors(array.offset_data());
        let marks = subtable.mark_array().ok()?;
        self.attach_mark((&marks, mark_index), &anchors, entries, (at, base))
    }

    /// `MarkLigPosFormat1::apply`: the mark attaches to the ligature's
    /// component it belongs to, or to its last component.
    fn mark_to_ligature(
        &mut self,
        subtable: &MarkLigPosFormat1<'_>,
        entries: &mut [Entry],
        at: usize,
    ) -> Option<usize> {
        let font = self.context.font;
        let mark_index = subtable.mark_coverage().ok()?.get(entries.get(at)?.glyph)?;
        let ligatures = subtable.ligature_coverage().ok()?;
        let accept = |entries: &[Entry], place: usize| {
            entries
                .get(place)
                .is_some_and(|entry| !entry.is_multiplied || entry.ligature_component() == 0)
        };
        let covered = |glyph: GlyphId| ligatures.get(glyph).is_some();
        let base = self.find_base(entries, at, &accept, &covered)?;
        let ligature_index = ligatures.get(entries.get(base)?.glyph)?;
        let array = subtable.ligature_array().ok()?;
        let attach = array
            .ligature_attaches()
            .get(usize::from(ligature_index))
            .ok()?;
        let count = attach.component_count();
        if count == 0 {
            return None;
        }
        let ligature = entries.get(base)?;
        let mark = entries.get(at)?;
        let (ligature_id, mark_id) = (ligature.ligature_id(), mark.ligature_id());
        let mark_component = mark.ligature_component();
        let component = if ligature_id != 0 && ligature_id == mark_id && mark_component > 0 {
            count.min(u16::from(mark_component)) - 1
        } else {
            count - 1
        };
        let record = attach
            .component_records()
            .get(usize::from(component))
            .ok()?;
        let anchors = record.ligature_anchors(attach.offset_data());
        let marks = subtable.mark_array().ok()?;
        let _ = font;
        self.attach_mark((&marks, mark_index), &anchors, entries, (at, base))
    }

    /// `MarkMarkPosFormat1::apply`: the mark attaches to the mark before
    /// it the lookup does not skip, where both belong to the same base or
    /// ligature component, or one of them is a ligature.
    fn mark_to_mark(
        &self,
        subtable: &MarkMarkPosFormat1<'_>,
        entries: &mut [Entry],
        at: usize,
    ) -> Option<usize> {
        let font = self.context.font;
        let mark_index = subtable
            .mark1_coverage()
            .ok()?
            .get(entries.get(at)?.glyph)?;
        let unfiltered = Context {
            properties: self.context.properties & !u32::from(IGNORE_FLAGS),
            ..self.context
        };
        let previous = unfiltered.previous(entries, at, false, None)?;
        let other = entries.get(previous)?;
        if glyph_properties(font, other) & MARK == 0 {
            return None;
        }
        let this = entries.get(at)?;
        let (first_id, second_id) = (this.ligature_id(), other.ligature_id());
        let (first_component, second_component) =
            (this.ligature_component(), other.ligature_component());
        let is_good = if first_id == second_id {
            first_id == 0 || first_component == second_component
        } else {
            (first_id > 0 && first_component == 0) || (second_id > 0 && second_component == 0)
        };
        if !is_good {
            return None;
        }
        let other_index = subtable.mark2_coverage().ok()?.get(other.glyph)?;
        let array = subtable.mark2_array().ok()?;
        let record = array.mark2_records().get(usize::from(other_index)).ok()?;
        let anchors = record.mark2_anchors(array.offset_data());
        let marks = subtable.mark1_array().ok()?;
        let mut unchanged = Apply {
            context: self.context,
            direction: self.direction,
            scale: self.scale,
            cache: &mut BaseCache::default(),
        };
        unchanged.attach_mark((&marks, mark_index), &anchors, entries, (at, previous))
    }

    /// `MarkArray::apply`: the mark at `at` placed so that its anchor of
    /// its class meets `anchors`' of that class on the glyph at `base`,
    /// plus the cross offsets of the base's cursive chain, and attached to
    /// it; `None` where the base has no anchor for the class.
    fn attach_mark<'table>(
        &mut self,
        (marks, mark_index): (&skrifa::raw::tables::gpos::MarkArray<'table>, u16),
        anchors: &skrifa::raw::ArrayOfNullableOffsets<
            'table,
            AnchorTable<'table>,
            skrifa::raw::types::Offset16,
        >,
        entries: &mut [Entry],
        (at, base): (usize, usize),
    ) -> Option<usize> {
        let record = marks.mark_records().get(usize::from(mark_index))?;
        let class = record.mark_class();
        let base_anchor = anchors.get(usize::from(class))?.ok()?;
        let mark_anchor = record.mark_anchor(marks.offset_data()).ok()?;
        let (mark_x, mark_y) = anchor_point(&mark_anchor, self.scale);
        let (base_x, base_y) = anchor_point(&base_anchor, self.scale);
        let base_offset = resolve_cross_offset(entries, base);
        let chain = i16::try_from(i64::try_from(base).ok()? - i64::try_from(at).ok()?);
        let mark = entries.get_mut(at)?;
        let Ok(chain) = chain else {
            mark.attach_chain = 0;
            return Some(at + 1);
        };
        mark.attach_chain = chain;
        mark.attach_type = ATTACH_MARK;
        mark.horizontal_offset = round_float(base_x - mark_x);
        mark.vertical_offset = round_float(base_y - mark_y).saturating_add(base_offset);
        Some(at + 1)
    }

    /// The first of `rules` that matches at `at` applied (`apply_lookup`
    /// without a change of the run's length): each of its lookups at its
    /// input glyph, then the position after its input.
    fn rules(
        &mut self,
        rules: &[Rule<'_>],
        entries: &mut [Entry],
        at: usize,
        nesting: u8,
    ) -> Option<usize> {
        let (rule, positions) = rules.iter().find_map(|rule| {
            matches_at(&self.context, rule, entries, at).map(|found| (rule, found))
        })?;
        let end = positions.last()? + 1;
        if nesting == 0 {
            return Some(end);
        }
        for record in &rule.records {
            let Some(&position) = positions.get(usize::from(record.sequence_index())) else {
                continue;
            };
            if position >= entries.len() {
                continue;
            }
            let _ = self.lookup_at(record.lookup_list_index(), entries, position, nesting - 1);
        }
        Some(end)
    }
}

/// `MarkBasePosFormat1::accept`: a glyph that is not a later part of a
/// multiple substitution, or one after a mark, after a glyph not from a
/// multiple substitution, or of another sequence.
fn accepts_base(font: &FontRef<'_>, entries: &[Entry], place: usize) -> bool {
    let Some(entry) = entries.get(place) else {
        return false;
    };
    if !entry.is_multiplied || entry.ligature_component() == 0 || place == 0 {
        return true;
    }
    let Some(before) = entries.get(place - 1) else {
        return true;
    };
    glyph_properties(font, before) & MARK != 0
        || !before.is_multiplied
        || entry.ligature_id() != before.ligature_id()
        || entry.ligature_component() != before.ligature_component().wrapping_add(1)
}

/// `resolve_cross_offset`: the vertical offset of the glyph at `place`
/// and of each glyph up its cursive chain.
fn resolve_cross_offset(entries: &[Entry], place: usize) -> i32 {
    let Some(first) = entries.get(place) else {
        return 0;
    };
    let mut offset = first.vertical_offset;
    let mut current = place;
    while let Some(entry) = entries.get(current) {
        if entry.attach_type & ATTACH_CURSIVE == 0 || entry.attach_chain == 0 {
            break;
        }
        let Some(parent) = current.checked_add_signed(isize::from(entry.attach_chain)) else {
            break;
        };
        let Some(next) = entries.get(parent) else {
            break;
        };
        current = parent;
        offset = offset.saturating_add(next.vertical_offset);
    }
    offset
}

/// `reverse_cursive_minor_offset`: the cursive chain of the glyph at
/// `place` reversed, so that what it was attached to attaches to it,
/// stopping at `new_parent`.
fn reverse_cursive_minor_offset(
    entries: &mut [Entry],
    place: usize,
    new_parent: usize,
    nesting: u8,
) {
    if nesting > MAXIMUM_NESTING {
        return;
    }
    let Some(entry) = entries.get(place) else {
        return;
    };
    let (chain, kind) = (entry.attach_chain, entry.attach_type);
    if chain == 0 || kind & ATTACH_CURSIVE == 0 {
        return;
    }
    if let Some(cleared) = entries.get_mut(place) {
        cleared.attach_chain = 0;
    }
    let Some(parent) = place.checked_add_signed(isize::from(chain)) else {
        return;
    };
    if parent >= entries.len() || parent == new_parent {
        return;
    }
    let Some(reversed) = chain.checked_neg() else {
        return;
    };
    reverse_cursive_minor_offset(entries, parent, new_parent, nesting + 1);
    let offset = entries.get(place).map_or(0, |entry| entry.vertical_offset);
    if let Some(moved) = entries.get_mut(parent) {
        moved.vertical_offset = offset.saturating_neg();
        moved.attach_chain = reversed;
        moved.attach_type = kind;
    }
}

/// `GPOS::position_finish_offsets` of a horizontal run in `direction`:
/// each attached glyph, from the run's start (or its end, right to left),
/// takes the offsets of what it is attached to (`propagate_attachment_offsets`).
pub(crate) fn finish_offsets(entries: &mut [Entry], direction: Direction) {
    let count = entries.len();
    match direction {
        Direction::LeftToRight => {
            for place in 0..count {
                if entries
                    .get(place)
                    .is_some_and(|entry| entry.attach_chain != 0)
                {
                    propagate(entries, place, direction, MAXIMUM_NESTING);
                }
            }
        }
        Direction::RightToLeft => {
            for place in (0..count).rev() {
                if entries
                    .get(place)
                    .is_some_and(|entry| entry.attach_chain != 0)
                {
                    propagate(entries, place, direction, MAXIMUM_NESTING);
                }
            }
        }
    }
}

/// `propagate_attachment_offsets` of the glyph at `place`.
fn propagate(entries: &mut [Entry], place: usize, direction: Direction, nesting: u8) {
    let Some(entry) = entries.get_mut(place) else {
        return;
    };
    let (chain, kind) = (entry.attach_chain, entry.attach_type);
    entry.attach_chain = 0;
    let Some(parent) = place.checked_add_signed(isize::from(chain)) else {
        return;
    };
    if parent >= entries.len() || nesting == 0 {
        return;
    }
    if entries
        .get(parent)
        .is_some_and(|found| found.attach_chain != 0)
    {
        propagate(entries, parent, direction, nesting - 1);
    }
    let Some(&base) = entries.get(parent) else {
        return;
    };
    if kind & ATTACH_CURSIVE != 0 {
        if let Some(entry) = entries.get_mut(place) {
            entry.vertical_offset = entry.vertical_offset.saturating_add(base.vertical_offset);
        }
        return;
    }
    let mut horizontal = entries
        .get(place)
        .map_or(0, |entry| entry.horizontal_offset)
        .saturating_add(base.horizontal_offset);
    let mut vertical = entries.get(place).map_or(0, |entry| entry.vertical_offset);
    let range = if parent < place {
        match direction {
            Direction::LeftToRight => (parent, place, false),
            Direction::RightToLeft => (parent + 1, place + 1, true),
        }
    } else {
        match direction {
            Direction::LeftToRight => (place, parent, true),
            Direction::RightToLeft => (place + 1, parent + 1, false),
        }
    };
    let (start, end, adds) = range;
    for between in entries.get(start..end).unwrap_or_default() {
        if adds {
            horizontal = horizontal.saturating_add(between.advance);
            vertical = vertical.saturating_add(between.vertical_advance);
        } else {
            horizontal = horizontal.saturating_sub(between.advance);
            vertical = vertical.saturating_sub(between.vertical_advance);
        }
    }
    if let Some(entry) = entries.get_mut(place) {
        entry.horizontal_offset = horizontal;
        entry.vertical_offset = vertical;
    }
}
