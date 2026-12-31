//! `HarfBuzz`'s buffer of a run being shaped and how its lookups step over
//! glyphs (`hb_ot_apply_context_t`, the `skipping_iterator_t` and its
//! `matcher_t`): a glyph a lookup's flags leave out is skipped (its
//! `GDEF` class, `check_glyph_property`), and a default ignorable is
//! skipped where it does not match (`may_skip`), unless it is a zero width
//! non-joiner a substitution's plain matching meets, a zero width joiner a
//! feature asks to keep, or a hidden one (`ignore_zwnj`, `ignore_zwj`,
//! `ignore_hidden`).
//!
//! A font without glyph classes in `GDEF` has its classes made from the
//! characters' general categories (`hb_synthesize_glyph_classes`).
use crate::unicode::Ignorable;
use skrifa::raw::TableProvider;
use skrifa::{FontRef, GlyphId};

/// `HB_OT_LAYOUT_GLYPH_PROPS_BASE_GLYPH`, `LookupFlag::IgnoreBaseGlyphs`.
const BASE_GLYPH: u16 = 0x02;

/// `HB_OT_LAYOUT_GLYPH_PROPS_LIGATURE`, `LookupFlag::IgnoreLigatures`.
const LIGATURE: u16 = 0x04;

/// `HB_OT_LAYOUT_GLYPH_PROPS_MARK`, `LookupFlag::IgnoreMarks`.
pub(crate) const MARK: u16 = 0x08;

/// `LookupFlag::IgnoreFlags`.
const IGNORE_FLAGS: u16 = 0x0E;

/// `LookupFlag::UseMarkFilteringSet`.
const USE_MARK_FILTERING_SET: u16 = 0x10;

/// `LookupFlag::MarkAttachmentType`.
const MARK_ATTACHMENT_TYPE: u16 = 0xFF00;

/// The `GDEF` glyph classes of a base glyph, a ligature and a mark.
const GDEF_CLASSES: [(u16, u16); 3] = [(1, BASE_GLYPH), (2, LIGATURE), (3, MARK)];

/// The shift of a mark attachment class into the glyph's properties.
const MARK_ATTACHMENT_SHIFT: u32 = 8;

/// One glyph of the buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Entry {
    /// The glyph.
    pub(crate) glyph: GlyphId,
    /// The index in its item of the character it came from.
    pub(crate) cluster: usize,
    /// What `HarfBuzz` recorded of its character as a default ignorable.
    pub(crate) ignorable: Ignorable,
    /// Whether a substitution wrote it (`_hb_glyph_info_substituted`).
    pub(crate) is_substituted: bool,
    /// The features that apply to it, as bits of [`Mask`]: every glyph
    /// has the global features', a character without a mirror in a right
    /// to left run `rtlm`'s, an Arabic letter its form's.
    pub(crate) mask: u32,
    /// Whether its character is a nonspacing mark (the general category
    /// `Mn`), which a font without glyph classes counts as a mark.
    pub(crate) is_mark_character: bool,
    /// Its advance in 16.16 positions.
    pub(crate) advance: i32,
}

impl Entry {
    /// `_hb_glyph_info_is_default_ignorable`: a default ignorable no
    /// substitution wrote.
    pub(crate) fn is_default_ignorable(&self) -> bool {
        self.ignorable != Ignorable::No && !self.is_substituted
    }
}

/// The table a lookup belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Table {
    /// `GSUB` (`table_index` 0).
    Substitution,
    /// `GPOS` (`table_index` 1).
    Positioning,
}

/// What steps over glyphs depends on, of the lookup being applied.
#[derive(Clone, Copy)]
pub(crate) struct Context<'font> {
    /// The font.
    pub(crate) font: &'font FontRef<'font>,
    /// Its table.
    pub(crate) table: Table,
    /// The lookup's flags, with its mark filtering set in the high half
    /// (`lookup_props`).
    pub(crate) properties: u32,
    /// Whether its feature skips zero width joiners (`auto_zwj`).
    pub(crate) is_auto_joiner: bool,
    /// The features it applies by, as bits of [`Mask`]: it applies to a
    /// glyph that has one of them.
    pub(crate) mask: u32,
}

/// The bits of the features' masks (`hb_ot_map_t`'s masks).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mask {
    /// Every glyph's: the global features.
    Global,
    /// `rtlm`, on the characters of a right to left run without a mirror
    /// in the font.
    Mirroring,
    /// An Arabic form's feature.
    Form(crate::arabic::Form),
}

impl Mask {
    /// The bit.
    pub(crate) fn bit(self) -> u32 {
        match self {
            Self::Global => 1,
            Self::Mirroring => 2,
            Self::Form(form) => {
                let place = crate::arabic::FORM_FEATURES
                    .iter()
                    .position(|(found, _)| *found == form)
                    .and_then(|index| u32::try_from(index).ok())
                    .unwrap_or(u32::MAX);
                4_u32.checked_shl(place).unwrap_or(0)
            }
        }
    }
}

impl std::fmt::Debug for Context<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Context")
            .field("table", &self.table)
            .field("properties", &self.properties)
            .finish_non_exhaustive()
    }
}

/// What a glyph a match meets is (`may_skip_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Skip {
    /// `SKIP_NO`.
    No,
    /// `SKIP_YES`.
    Yes,
    /// `SKIP_MAYBE`.
    Maybe,
}

/// What a match does at a glyph (`match_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// `MATCH`.
    Match,
    /// `NOT_MATCH`.
    NotMatch,
    /// `SKIP`.
    Skip,
}

/// The properties of `entry`'s glyph from the font's `GDEF`: its class,
/// and a mark's attachment class above it; without glyph classes, a mark
/// for a nonspacing mark that is not a default ignorable, else a base
/// glyph (`hb_synthesize_glyph_classes`).
pub(crate) fn glyph_properties(font: &FontRef<'_>, entry: &Entry) -> u16 {
    let glyph = entry.glyph;
    let synthesized = if entry.is_mark_character && entry.ignorable == Ignorable::No {
        MARK
    } else {
        BASE_GLYPH
    };
    let Ok(gdef) = font.gdef() else {
        return synthesized;
    };
    let Some(Ok(classes)) = gdef.glyph_class_def() else {
        return synthesized;
    };
    let class = classes.get(glyph);
    let found = GDEF_CLASSES
        .iter()
        .find(|(wanted, _)| *wanted == class)
        .map_or(0, |(_, properties)| *properties);
    if found != MARK {
        return found;
    }
    let attachment = gdef
        .mark_attach_class_def()
        .and_then(Result::ok)
        .map_or(0, |table| table.get(glyph));
    found | attachment.wrapping_shl(MARK_ATTACHMENT_SHIFT)
}

/// Whether the mark filtering set `set` covers `glyph`.
fn mark_set_covers(font: &FontRef<'_>, set: u16, glyph: GlyphId) -> bool {
    let Ok(gdef) = font.gdef() else {
        return false;
    };
    let Some(Ok(sets)) = gdef.mark_glyph_sets_def() else {
        return false;
    };
    sets.coverages()
        .get(usize::from(set))
        .ok()
        .and_then(|coverage| coverage.get(glyph))
        .is_some()
}

impl Context<'_> {
    /// `check_glyph_property`: whether the lookup's flags keep `entry`.
    pub(crate) fn keeps(&self, entry: &Entry) -> bool {
        let properties = glyph_properties(self.font, entry);
        let flags = u16::try_from(self.properties & 0xFFFF).unwrap_or_default();
        if properties & flags & IGNORE_FLAGS != 0 {
            return false;
        }
        if properties & MARK == 0 {
            return true;
        }
        if flags & USE_MARK_FILTERING_SET != 0 {
            let set = u16::try_from(self.properties >> 16).unwrap_or_default();
            return mark_set_covers(self.font, set, entry.glyph);
        }
        if flags & MARK_ATTACHMENT_TYPE != 0 {
            return flags & MARK_ATTACHMENT_TYPE == properties & MARK_ATTACHMENT_TYPE;
        }
        true
    }

    /// Whether `entry` has one of the lookup's features.
    pub(crate) fn has_mask(&self, entry: &Entry) -> bool {
        entry.mask & self.mask != 0
    }

    /// `matcher_t::may_skip` of `entry`, matching a context where
    /// `is_context`.
    fn may_skip(&self, entry: &Entry, is_context: bool) -> Skip {
        if !self.keeps(entry) {
            return Skip::Yes;
        }
        let is_positioning = self.table == Table::Positioning;
        let ignores_non_joiner = is_positioning || is_context;
        let ignores_joiner = is_context || self.is_auto_joiner;
        let ignores_hidden = is_positioning;
        let is_skipped = entry.is_default_ignorable()
            && (ignores_non_joiner || entry.ignorable != Ignorable::NonJoiner)
            && (ignores_joiner || entry.ignorable != Ignorable::Joiner)
            && (ignores_hidden || entry.ignorable != Ignorable::Hidden);
        if is_skipped {
            Skip::Maybe
        } else {
            Skip::No
        }
    }

    /// `skipping_iterator_t::match` of `entry` against `wanted` (`None`:
    /// no match function), matching a context where `is_context`.
    fn step(
        &self,
        entry: &Entry,
        is_context: bool,
        wanted: Option<&dyn Fn(GlyphId) -> bool>,
    ) -> Step {
        let skip = self.may_skip(entry, is_context);
        if skip == Skip::Yes {
            return Step::Skip;
        }
        let has_mask = is_context || self.has_mask(entry);
        let matched = match wanted {
            _ if !has_mask => Some(false),
            Some(accepts) => Some(accepts(entry.glyph)),
            None => None,
        };
        let is_match = matched == Some(true) || (matched.is_none() && skip == Skip::No);
        if is_match {
            return Step::Match;
        }
        if skip == Skip::No {
            return Step::NotMatch;
        }
        Step::Skip
    }

    /// `skipping_iterator_t::next` from `from`: the index of the next glyph
    /// that matches `wanted`, `None` where one does not match first or the
    /// buffer ends.
    pub(crate) fn next(
        &self,
        entries: &[Entry],
        from: usize,
        is_context: bool,
        wanted: Option<&dyn Fn(GlyphId) -> bool>,
    ) -> Option<usize> {
        let mut at = from;
        loop {
            at += 1;
            let entry = entries.get(at)?;
            match self.step(entry, is_context, wanted) {
                Step::Match => return Some(at),
                Step::NotMatch => return None,
                Step::Skip => {}
            }
        }
    }

    /// `skipping_iterator_t::prev` from `from`: the index of the glyph
    /// before it that matches `wanted`.
    pub(crate) fn previous(
        &self,
        entries: &[Entry],
        from: usize,
        is_context: bool,
        wanted: Option<&dyn Fn(GlyphId) -> bool>,
    ) -> Option<usize> {
        let mut at = from;
        loop {
            at = at.checked_sub(1)?;
            let entry = entries.get(at)?;
            match self.step(entry, is_context, wanted) {
                Step::Match => return Some(at),
                Step::NotMatch => return None,
                Step::Skip => {}
            }
        }
    }
}
