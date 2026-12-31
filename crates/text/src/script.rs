//! The script runs of a word (Blink's `RunSegmenter`, its
//! `ScriptRunIterator`) and the plan `HarfBuzz` makes of a run: the script
//! tags it looks the font's layout up by (`hb_ot_tags_from_script_and_language`
//! and `hb_ot_layout_table_select_script`: the script's tag, then `DFLT`,
//! `dflt` and `latn`), the default language system, and the direction it
//! shapes the run in (`hb_ensure_native_direction`: a right to left run
//! of a script written left to right is shaped left to right with its
//! characters reversed).
//!
//! # Incomplete
//! A character of the common or inherited script takes the script of the
//! run before it (the first real script of the word where none is
//! before); the script extensions and the paired brackets
//! `ScriptRunIterator` also weighs are not, and neither are `HarfBuzz`'s
//! newer script tags (`dev2` and the other Indic ones). The run of a left
//! to right script in a right to left run (made by a right to left
//! override) has its characters reversed one by one, not by grapheme. A
//! number run is told by the characters' `Alphabetic` and `Numeric`
//! properties, not by the general categories of letters and decimal
//! digits, and regional indicators are not looked for.
use skrifa::Tag;
use skrifa::raw::tables::layout::{LangSys, ScriptList};
use unicode_script::{Script, UnicodeScript};

/// The tags tried after the script's own, in `HarfBuzz`'s order.
const FALLBACK_TAGS: [Tag; 3] = [Tag::new(b"DFLT"), Tag::new(b"dflt"), Tag::new(b"latn")];

/// The ISO 15924 codes of the scripts `hb_script_get_horizontal_direction`
/// writes right to left.
const RIGHT_TO_LEFT_SCRIPTS: [&str; 36] = [
    "Arab", "Hebr", "Syrc", "Thaa", "Cprt", "Khar", "Phnx", "Nkoo", "Lydi", "Avst", "Armi", "Phli",
    "Prti", "Sarb", "Orkh", "Samr", "Mand", "Merc", "Mero", "Mani", "Mend", "Nbat", "Narb", "Palm",
    "Phlp", "Hatr", "Adlm", "Rohg", "Sogo", "Sogd", "Elym", "Chrs", "Yezi", "Ougr", "Gara", "Sidt",
];

/// The ISO 15924 codes of the scripts written either way, and of no
/// script (`HB_DIRECTION_INVALID`).
const EITHER_WAY_SCRIPTS: [&str; 6] = ["Hung", "Ital", "Runr", "Zyyy", "Zinh", "Zzzz"];

/// `hb_ot_old_tag_from_script`'s exceptions to the lowercase code.
const OLD_TAG_EXCEPTIONS: [(&str, Tag); 5] = [
    ("Hira", Tag::new(b"kana")),
    ("Laoo", Tag::new(b"lao ")),
    ("Yiii", Tag::new(b"yi  ")),
    ("Nkoo", Tag::new(b"nko ")),
    ("Vaii", Tag::new(b"vai ")),
];

/// The scripts Blink counts as cursive, where letter spacing applies
/// only to spaces (`IsCursiveScript`).
const CURSIVE_SCRIPTS: [&str; 7] = ["Arab", "Rohg", "Mand", "Mong", "Nkoo", "Phag", "Syrc"];

/// A run's direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    /// Left to right.
    LeftToRight,
    /// Right to left.
    RightToLeft,
}

impl Direction {
    /// The direction of a run that is right to left where
    /// `is_right_to_left`.
    fn of(is_right_to_left: bool) -> Self {
        if is_right_to_left {
            Self::RightToLeft
        } else {
            Self::LeftToRight
        }
    }
}

/// The shaper `HarfBuzz` picks for a script (`hb_ot_shaper_categorize`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shaper {
    /// `_hb_ot_shaper_default`.
    Default,
    /// `_hb_ot_shaper_arabic`, for the Arabic script.
    Arabic,
}

/// How `HarfBuzz` shapes a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Plan {
    /// The script's tag, tried before [`FALLBACK_TAGS`].
    tag: Tag,
    /// The run's direction in the text, which picks the direction's
    /// features and mirrors characters (the plan's and `target_direction`).
    pub(crate) target: Direction,
    /// The direction it is shaped in, right to left with its glyphs
    /// reversed after their positions; where it differs from the target,
    /// its characters were reversed to shape it in the script's own
    /// direction (`_hb_ot_layout_reverse_graphemes`).
    pub(crate) shaped: Direction,
    /// Whether Blink counts the script as cursive.
    pub(crate) is_cursive: bool,
    /// The shaper.
    pub(crate) shaper: Shaper,
}

impl Plan {
    /// The plan of a run of `characters` of `script` in a run of the
    /// direction `is_right_to_left`: a run of a right to left script in a
    /// left to right run that holds numbers and no letter keeps its
    /// direction.
    pub(crate) fn new(characters: &[char], script: Script, is_right_to_left: bool) -> Self {
        let code = script.short_name();
        let lowered = code.to_ascii_lowercase();
        let tag = OLD_TAG_EXCEPTIONS
            .iter()
            .find(|(name, _)| *name == code)
            .map_or_else(
                || Tag::new_checked(lowered.as_bytes()).unwrap_or_default(),
                |(_, tag)| *tag,
            );
        let has_letter = characters.iter().any(|character| character.is_alphabetic());
        let has_number = characters.iter().any(|character| character.is_numeric());
        let is_number_run = !is_right_to_left && has_number && !has_letter;
        let is_native_right_to_left = RIGHT_TO_LEFT_SCRIPTS.contains(&code) && !is_number_run;
        let is_either_way = EITHER_WAY_SCRIPTS.contains(&code);
        let is_reversed = !is_either_way && is_native_right_to_left != is_right_to_left;
        let shaper = if script == Script::Arabic {
            Shaper::Arabic
        } else {
            Shaper::Default
        };
        Self {
            tag,
            target: Direction::of(is_right_to_left),
            shaped: Direction::of(is_right_to_left != is_reversed),
            is_cursive: CURSIVE_SCRIPTS.contains(&code),
            shaper,
        }
    }

    /// The default language system of the first script of the list the
    /// font has, of the run's tag and [`FALLBACK_TAGS`].
    pub(crate) fn language<'font>(&self, scripts: &ScriptList<'font>) -> Option<LangSys<'font>> {
        std::iter::once(&self.tag)
            .chain(FALLBACK_TAGS.iter())
            .find_map(|tag| {
                let record = scripts
                    .script_records()
                    .iter()
                    .find(|record| record.script_tag() == *tag)?;
                let script = record.script(scripts.offset_data()).ok()?;
                script.default_lang_sys()?.ok()
            })
    }
}

/// Whether `script` is the common or the inherited one.
fn is_common(script: Script) -> bool {
    matches!(script, Script::Common | Script::Inherited)
}

/// The script runs of `characters`: each run's start, end and script.
pub(crate) fn runs(characters: &[char]) -> Vec<(usize, usize, Script)> {
    let first = characters
        .iter()
        .map(UnicodeScript::script)
        .find(|script| !is_common(*script))
        .unwrap_or(Script::Common);
    let mut found: Vec<(usize, usize, Script)> = Vec::new();
    for (index, character) in characters.iter().enumerate() {
        let own = character.script();
        let current = found.last().map_or(first, |(_, _, script)| *script);
        let script = if is_common(own) {
            current
        } else {
            own
        };
        match found.last_mut() {
            Some((_, end, last)) if *last == script => *end = index + 1,
            _ => found.push((index, index + 1, script)),
        }
    }
    found
}
