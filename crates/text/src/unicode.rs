//! The character properties the canvas's text preparation and `HarfBuzz`
//! read: which characters the canvas turns into spaces or zero width
//! spaces, which may hold right to left text, which `HarfBuzz` hides as
//! default ignorables, and their mirrors.

/// A space (`kSpace`).
pub(crate) const SPACE: char = ' ';

/// The zero width space (`kZeroWidthSpace`).
pub(crate) const ZERO_WIDTH_SPACE: char = '\u{200B}';

/// The zero width non-joiner (`kZeroWidthNonJoiner`).
const ZERO_WIDTH_NON_JOINER: char = '\u{200C}';

/// The zero width joiner (`kZeroWidthJoiner`).
const ZERO_WIDTH_JOINER: char = '\u{200D}';

/// The combining grapheme joiner.
const COMBINING_GRAPHEME_JOINER: char = '\u{34F}';

/// The line and paragraph separators, which Blink's glyph lookup maps as
/// a space (`HarfBuzzGetGlyph`).
const SEPARATORS: [char; 2] = ['\u{2028}', '\u{2029}'];

/// `Character::IsNormalizedCanvasSpaceCharacter`: tab, line feed, line
/// tabulation, form feed and carriage return.
pub(crate) fn is_canvas_space(character: char) -> bool {
    matches!(character, '\u{9}'..='\u{D}')
}

/// `Character::TreatAsSpace` less the no-break space, which the text
/// preparation keeps: space, tab and line feed.
pub(crate) fn is_treated_as_space(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\n')
}

/// `Character::TreatAsZeroWidthSpaceInComplexScriptLegacy`: form feed,
/// carriage return, soft hyphen, zero width space, the left to right and
/// right to left marks, the embeddings and overrides, the zero width
/// no-break space and the object replacement character.
pub(crate) fn is_legacy_zero_width_space(character: char) -> bool {
    matches!(
        character,
        '\u{C}'
            | '\u{D}'
            | '\u{AD}'
            | '\u{200B}'
            | '\u{200E}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{FEFF}'
            | '\u{FFFC}'
    )
}

/// `Character::TreatAsZeroWidthSpace`, which letter spacing passes over:
/// form feed, carriage return, the object replacement character, the zero
/// width joiners and every default ignorable code point
/// (`DerivedCoreProperties`).
pub(crate) fn is_zero_width_space(character: char) -> bool {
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

/// `Character::MaybeBidiRtl`: a character from U+0590 on that may be of a
/// right to left text, the zero width space, the general punctuation's
/// quotes, the CJK ranges, the half and full width forms and the kana
/// extensions left out.
pub(crate) fn maybe_bidi_right_to_left(character: char) -> bool {
    let code = u32::from(character);
    code >= 0x0590
        && character != ZERO_WIDTH_SPACE
        && !(0x2010..=0x2029).contains(&code)
        && !(0x206A..=0xD7FF).contains(&code)
        && !(0xFF00..=0xFFFF).contains(&code)
        && !(0x1AFF0..=0x1B16F).contains(&code)
}

/// What `HarfBuzz` records of a default ignorable character
/// (`_hb_glyph_info_set_unicode_props`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ignorable {
    /// Not a default ignorable.
    No,
    /// The zero width non-joiner (`UPROPS_MASK_Cf_ZWNJ`).
    NonJoiner,
    /// The zero width joiner (`UPROPS_MASK_Cf_ZWJ`).
    Joiner,
    /// The Mongolian free variation selectors, the tag characters and
    /// the combining grapheme joiner (`UPROPS_MASK_HIDDEN`): hidden, yet
    /// not skipped by the substitutions.
    Hidden,
    /// Any other default ignorable.
    Other,
}

/// `hb_unicode_funcs_t::is_default_ignorable`, `HarfBuzz`'s own list.
fn is_default_ignorable(character: char) -> bool {
    let code = u32::from(character);
    matches!(
        code,
        0x00AD
            | 0x034F
            | 0x061C
            | 0x17B4..=0x17B5
            | 0x180B..=0x180F
            | 0x200B..=0x200F
            | 0x202A..=0x202E
            | 0x2060..=0x206F
            | 0xFE00..=0xFE0F
            | 0xFEFF
            | 0xFFF0..=0xFFF8
            | 0x1D173..=0x1D17A
            | 0xE0000..=0xE0FFF
    )
}

/// The default ignorable kind of `character`, as `HarfBuzz` sets its
/// properties: only from U+0080 on.
pub(crate) fn ignorable(character: char) -> Ignorable {
    if u32::from(character) < 0x80 || !is_default_ignorable(character) {
        return Ignorable::No;
    }
    let code = u32::from(character);
    match character {
        ZERO_WIDTH_NON_JOINER => Ignorable::NonJoiner,
        ZERO_WIDTH_JOINER => Ignorable::Joiner,
        COMBINING_GRAPHEME_JOINER => Ignorable::Hidden,
        _ if matches!(code, 0x180B..=0x180D | 0x180F | 0xE0020..=0xE007F) => Ignorable::Hidden,
        _ => Ignorable::Other,
    }
}

/// The character Blink's glyph lookup asks the font for in place of
/// `character`: a space for the line and paragraph separators.
pub(crate) fn glyph_character(character: char) -> char {
    if SEPARATORS.contains(&character) {
        SPACE
    } else {
        character
    }
}

/// `Bidi_Mirroring_Glyph` of `character`, `None` where it has none.
pub(crate) fn mirror(character: char) -> Option<char> {
    let table = &crate::mirroring::MIRRORS;
    let found = table
        .binary_search_by(|(from, _)| from.cmp(&character))
        .ok()?;
    table.get(found).map(|(_, to)| *to)
}
