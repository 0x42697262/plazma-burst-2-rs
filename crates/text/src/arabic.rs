//! `HarfBuzz`'s Arabic shaper's joining (`arabic_joining`): each
//! character's joining type (`joining_type`, the packed table `HarfBuzz`
//! generates from `ArabicShaping.txt`, `UnicodeData.txt` and `Blocks.txt`
//! of Unicode 17, with the general category choosing between transparent
//! and non-joining where the table leaves it open), run through the
//! joining state machine, which gives each character the form it takes
//! (`isol`, `fina`, `fin2`, `fin3`, `medi`, `med2`, `init`) and may change
//! the form of the character before; transparent characters (marks,
//! format characters) are passed over and take none. The characters of
//! the word around the run (up to five on each side, `HB_BUFFER_CONTEXT_LENGTH`)
//! are its context.
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

/// `_hb_arabic_joining_u8`.
const JOINING: [u8; 737] = [
    0, 16, 2, 0, 0, 0, 3, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 96, 135, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 10, 0, 0,
    0, 0, 0, 0, 0, 0, 8, 16, 24, 32, 40, 48, 0, 56, 0, 64, 72, 80, 0, 0, 0, 0, 88, 96, 104, 0, 0,
    0, 0, 0, 112, 120, 0, 0, 0, 0, 0, 0, 0, 128, 0, 0, 0, 0, 0, 0, 0, 0, 0, 136, 0, 0, 144, 0, 0,
    0, 0, 0, 152, 0, 0, 0, 0, 0, 0, 160, 168, 176, 184, 192, 0, 0, 200, 208, 0, 0, 0, 0, 0, 0, 0,
    0, 216, 224, 0, 0, 0, 0, 0, 0, 0, 0, 8, 9, 0, 0, 10, 11, 12, 1, 1, 13, 0, 0, 0, 14, 15, 1, 1,
    2, 2, 4, 1, 1, 1, 1, 16, 17, 18, 3, 0, 19, 0, 20, 0, 21, 22, 23, 1, 24, 0, 0, 0, 25, 1, 26, 1,
    27, 28, 4, 0, 29, 1, 1, 1, 30, 0, 31, 32, 5, 33, 34, 35, 36, 2, 2, 37, 38, 6, 0, 1, 39, 40, 5,
    1, 7, 0, 0, 41, 0, 0, 0, 42, 43, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 7, 44, 1, 1, 1, 1, 45,
    0, 0, 0, 46, 0, 0, 0, 47, 0, 0, 0, 0, 0, 0, 48, 6, 0, 0, 1, 1, 1, 1, 1, 1, 49, 0, 50, 51, 52,
    53, 54, 55, 0, 0, 56, 57, 58, 0, 0, 59, 0, 0, 60, 1, 1, 1, 61, 0, 0, 0, 62, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 63, 1, 64, 0, 65, 0, 0, 0, 66, 1, 67, 0, 0, 0, 0, 0, 68, 69, 70, 71, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 3, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 72, 73, 0,
    0, 0, 0, 0, 0, 119, 119, 119, 119, 51, 51, 51, 51, 34, 34, 34, 34, 119, 119, 7, 119, 34, 51,
    51, 51, 35, 51, 51, 51, 0, 119, 119, 119, 115, 119, 119, 119, 0, 0, 0, 119, 112, 7, 119, 119,
    3, 34, 34, 35, 35, 51, 51, 35, 34, 50, 51, 51, 50, 115, 119, 119, 119, 119, 119, 51, 39, 34,
    32, 34, 50, 35, 34, 34, 34, 34, 35, 35, 51, 34, 39, 119, 119, 119, 119, 34, 119, 51, 115, 55,
    119, 119, 119, 103, 116, 51, 83, 37, 34, 51, 51, 50, 50, 53, 50, 83, 119, 119, 39, 51, 35, 34,
    51, 51, 51, 35, 50, 51, 35, 35, 50, 51, 119, 51, 51, 51, 51, 115, 119, 119, 119, 115, 119, 119,
    50, 51, 51, 34, 51, 51, 50, 34, 114, 119, 119, 119, 3, 51, 51, 32, 35, 114, 119, 119, 34, 50,
    51, 3, 48, 51, 51, 50, 51, 34, 2, 50, 35, 50, 51, 51, 119, 112, 119, 119, 119, 119, 119, 48,
    119, 115, 119, 112, 0, 0, 96, 54, 115, 115, 119, 119, 119, 119, 48, 119, 119, 119, 119, 7, 119,
    119, 119, 0, 51, 1, 119, 119, 51, 51, 35, 32, 32, 2, 16, 34, 34, 50, 51, 19, 51, 51, 35, 51,
    35, 0, 114, 119, 119, 55, 51, 35, 35, 35, 34, 51, 35, 51, 50, 34, 35, 119, 119, 119, 39, 34,
    50, 3, 49, 51, 51, 51, 51, 50, 119, 119, 119, 50, 115, 51, 51, 35, 51, 51, 51, 51, 3, 119, 55,
    51, 114, 119, 51, 51, 34, 51, 51, 119, 119, 119, 3, 51, 34, 2, 35, 50, 35, 51, 48, 34, 3, 0,
    32, 19, 119, 119, 51, 51, 119, 119, 119, 103, 119, 119,
];

/// The offsets of the packed table's levels (`packtab: [2^4,2^3,2^3,2^3]`).
const LEVELS: (usize, usize, usize) = (123, 209, 441);

/// The first code point the table does not cover.
const TABLE_END: u32 = 125_260;

/// `JOINING_TYPE_U`: does not join.
const NON_JOINING: u8 = 0;

/// `JOINING_TYPE_T`: transparent.
const TRANSPARENT: u8 = 6;

/// `JOINING_TYPE_X`: the general category decides.
const UNDECIDED: u8 = 7;

/// How many characters of context `HarfBuzz` keeps on each side.
pub(crate) const CONTEXT_LENGTH: usize = 5;

/// A form a character takes, in the order of the features (`arabic_action_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Form {
    /// `isol`.
    Isolated,
    /// `fina`.
    Final,
    /// `fin2`.
    Final2,
    /// `fin3`.
    Final3,
    /// `medi`.
    Medial,
    /// `med2`.
    Medial2,
    /// `init`.
    Initial,
}

/// The features of the forms, in their order.
pub(crate) const FORM_FEATURES: [(Form, skrifa::Tag); 7] = [
    (Form::Isolated, skrifa::Tag::new(b"isol")),
    (Form::Final, skrifa::Tag::new(b"fina")),
    (Form::Final2, skrifa::Tag::new(b"fin2")),
    (Form::Final3, skrifa::Tag::new(b"fin3")),
    (Form::Medial, skrifa::Tag::new(b"medi")),
    (Form::Medial2, skrifa::Tag::new(b"med2")),
    (Form::Initial, skrifa::Tag::new(b"init")),
];

/// One cell of the state machine: the form the character before takes,
/// the character's own, the next state.
type Cell = (Option<Form>, Option<Form>, usize);

/// `arabic_state_table`, by state and by joining type (`U`, `L`, `R`,
/// `D`, `ALAPH`, `DALATH_RISH`).
const STATES: [[Cell; 6]; 7] = {
    use Form::{Final, Final2, Final3, Initial, Isolated, Medial, Medial2};
    [
        [
            (None, None, 0),
            (None, Some(Isolated), 2),
            (None, Some(Isolated), 1),
            (None, Some(Isolated), 2),
            (None, Some(Isolated), 1),
            (None, Some(Isolated), 6),
        ],
        [
            (None, None, 0),
            (None, Some(Isolated), 2),
            (None, Some(Isolated), 1),
            (None, Some(Isolated), 2),
            (None, Some(Final2), 5),
            (None, Some(Isolated), 6),
        ],
        [
            (None, None, 0),
            (None, Some(Isolated), 2),
            (Some(Initial), Some(Final), 1),
            (Some(Initial), Some(Final), 3),
            (Some(Initial), Some(Final), 4),
            (Some(Initial), Some(Final), 6),
        ],
        [
            (None, None, 0),
            (None, Some(Isolated), 2),
            (Some(Medial), Some(Final), 1),
            (Some(Medial), Some(Final), 3),
            (Some(Medial), Some(Final), 4),
            (Some(Medial), Some(Final), 6),
        ],
        [
            (None, None, 0),
            (None, Some(Isolated), 2),
            (Some(Medial2), Some(Isolated), 1),
            (Some(Medial2), Some(Isolated), 2),
            (Some(Medial2), Some(Final2), 5),
            (Some(Medial2), Some(Isolated), 6),
        ],
        [
            (None, None, 0),
            (None, Some(Isolated), 2),
            (Some(Isolated), Some(Isolated), 1),
            (Some(Isolated), Some(Isolated), 2),
            (Some(Isolated), Some(Final2), 5),
            (Some(Isolated), Some(Isolated), 6),
        ],
        [
            (None, None, 0),
            (None, Some(Isolated), 2),
            (None, Some(Isolated), 1),
            (None, Some(Isolated), 2),
            (None, Some(Final3), 5),
            (None, Some(Isolated), 6),
        ],
    ]
};

/// `_hb_arabic_joining_b4`: the 4-bit entry `index` of the table from
/// `offset`.
fn nibble(offset: usize, index: usize) -> usize {
    let byte = JOINING.get(offset + (index >> 1)).copied().unwrap_or(0);
    usize::from((byte >> ((index & 1) << 2)) & 15)
}

/// The table's entry at `offset + index`.
fn byte(offset: usize, index: usize) -> usize {
    usize::from(JOINING.get(offset + index).copied().unwrap_or(0))
}

/// `_hb_arabic_joining_joining_type`.
fn table_type(character: char) -> u8 {
    let code = u32::from(character);
    if code >= TABLE_END {
        return UNDECIDED;
    }
    let Ok(code) = usize::try_from(code) else {
        return UNDECIDED;
    };
    let (second, third, fourth) = LEVELS;
    let first = nibble(0, code >> 9);
    let middle = byte(second, (first << 3) + ((code >> 6) & 7));
    let last = byte(third, middle + ((code >> 3) & 7));
    u8::try_from(nibble(fourth, (last << 3) + (code & 7))).unwrap_or(UNDECIDED)
}

/// `get_joining_type`: the table's type, or where it is undecided,
/// transparent for a nonspacing or enclosing mark or a format character,
/// else non-joining.
fn joining_type(character: char) -> u8 {
    let found = table_type(character);
    if found != UNDECIDED {
        return found;
    }
    match character.general_category() {
        GeneralCategory::NonspacingMark
        | GeneralCategory::EnclosingMark
        | GeneralCategory::Format => TRANSPARENT,
        _ => NON_JOINING,
    }
}

/// `arabic_joining` of the run `characters` with the word's characters
/// `before` it (nearest first) and `after` it: each character's form.
pub(crate) fn forms(characters: &[char], before: &[char], after: &[char]) -> Vec<Option<Form>> {
    let mut found: Vec<Option<Form>> = vec![None; characters.len()];
    let mut state = 0_usize;
    let cell = |state: usize, kind: u8| -> Option<Cell> {
        STATES.get(state)?.get(usize::from(kind)).copied()
    };
    for character in before.iter().take(CONTEXT_LENGTH) {
        let kind = joining_type(*character);
        if kind == TRANSPARENT {
            continue;
        }
        if let Some((_, _, next)) = cell(state, kind) {
            state = next;
        }
        break;
    }
    let mut previous: Option<usize> = None;
    for (index, character) in characters.iter().enumerate() {
        let kind = joining_type(*character);
        if kind == TRANSPARENT {
            continue;
        }
        let Some((previous_form, own, next)) = cell(state, kind) else {
            continue;
        };
        if let (Some(form), Some(at)) = (previous_form, previous)
            && let Some(slot) = found.get_mut(at)
        {
            *slot = Some(form);
        }
        if let Some(slot) = found.get_mut(index) {
            *slot = own;
        }
        previous = Some(index);
        state = next;
    }
    for character in after.iter().take(CONTEXT_LENGTH) {
        let kind = joining_type(*character);
        if kind == TRANSPARENT {
            continue;
        }
        if let (Some((Some(form), _, _)), Some(at)) = (cell(state, kind), previous)
            && let Some(slot) = found.get_mut(at)
        {
            *slot = Some(form);
        }
        break;
    }
    found
}
