//! The canvas's text cut into the items Blink shapes (`PlainTextNode`):
//! its characters normalized (`NormalizeSpacesAndMaybeBidi`: the canvas's
//! space characters and tabs and line feeds become spaces, the characters
//! Blink treats as zero width spaces in complex scripts become U+200B),
//! its bidirectional runs found in visual order where it may hold right to
//! left text (`BidiParagraph`, the Unicode bidirectional algorithm on the
//! text as given, the paragraph left to right as the page's canvas is),
//! and each run cut into words (`SegmentWord`, `NextWordEndIndex`: a
//! space, a tab or a zero width space is a word of its own), a right to
//! left run's words in reverse order.
//!
//! # Incomplete
//! A word also ends before an ideograph, a CJK symbol or an emoji and
//! those are words of their own (`IsCjkIdeographOrSymbol`); they are not
//! told apart here (no font of the page has them: the browser draws them
//! from a system font).
use crate::unicode::{
    SPACE, ZERO_WIDTH_SPACE, is_canvas_space, is_legacy_zero_width_space, is_treated_as_space,
    maybe_bidi_right_to_left,
};
use unicode_bidi::{BidiInfo, Level};

/// One item: a word of one direction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item {
    /// Its normalized characters.
    pub(crate) characters: Vec<char>,
    /// Whether it is right to left.
    pub(crate) is_right_to_left: bool,
}

/// The character the text preparation puts in place of `character`: a
/// space for a space character, a zero width space for a character
/// treated as one, else itself.
fn normalized(character: char) -> char {
    if is_canvas_space(character) || is_treated_as_space(character) {
        return SPACE;
    }
    if is_legacy_zero_width_space(character) {
        return ZERO_WIDTH_SPACE;
    }
    character
}

/// `NormalizeSpacesAndMaybeBidiInternal` of a canvas's text: the
/// normalized characters, and whether a character may be of right to
/// left text.
fn normalize(text: &str) -> (Vec<char>, bool) {
    let maybe_bidi = text.chars().any(maybe_bidi_right_to_left);
    (text.chars().map(normalized).collect(), maybe_bidi)
}

/// `IsWordDelimiter<true>`: a space, a tab or a zero width space.
fn is_word_delimiter(character: char) -> bool {
    matches!(character, ' ' | '\t' | ZERO_WIDTH_SPACE)
}

/// `SegmentWord`'s words of `characters`: a delimiter alone, or a run up
/// to the next delimiter.
fn words(characters: &[char]) -> Vec<Vec<char>> {
    let mut found = Vec::new();
    let mut current: Vec<char> = Vec::new();
    for character in characters {
        if is_word_delimiter(*character) {
            if !current.is_empty() {
                found.push(std::mem::take(&mut current));
            }
            found.push(vec![*character]);
        } else {
            current.push(*character);
        }
    }
    if !current.is_empty() {
        found.push(current);
    }
    found
}

/// `SegmentWord` of `characters` in a run of direction
/// `is_right_to_left`, its items added to `items`.
fn segment_word(items: &mut Vec<Item>, characters: &[char], is_right_to_left: bool) {
    let mut found: Vec<Item> = words(characters)
        .into_iter()
        .map(|characters| Item {
            characters,
            is_right_to_left,
        })
        .collect();
    if is_right_to_left {
        found.reverse();
    }
    items.extend(found);
}

/// The bidirectional runs of `text` in visual order (`GetVisualRuns`),
/// each its start and end in characters and whether it is right to left;
/// `None` where the text is all left to right (`IsUnidirectional`).
fn visual_runs(text: &str) -> Option<Vec<(usize, usize, bool)>> {
    let info = BidiInfo::new(text, Some(Level::ltr()));
    let paragraph = info.paragraphs.first()?;
    let (levels, runs) = info.visual_runs(paragraph, paragraph.range.clone());
    if levels.iter().all(|level| *level == Level::ltr()) {
        return None;
    }
    let character_at = |byte: usize| text.get(..byte).map_or(0, |before| before.chars().count());
    let mut found = Vec::new();
    for run in runs {
        let is_right_to_left = levels.get(run.start).is_some_and(Level::is_rtl);
        found.push((
            character_at(run.start),
            character_at(run.end),
            is_right_to_left,
        ));
    }
    Some(found)
}

/// `PlainTextNode::SegmentText` of a canvas's `text`: its items in visual
/// order.
pub(crate) fn items(text: &str) -> Vec<Item> {
    let (normalized, maybe_bidi) = normalize(text);
    let mut items = Vec::new();
    if maybe_bidi && let Some(runs) = visual_runs(text) {
        for (start, end, is_right_to_left) in runs {
            if let Some(characters) = normalized.get(start..end) {
                segment_word(&mut items, characters, is_right_to_left);
            }
        }
    }
    if items.is_empty() {
        segment_word(&mut items, &normalized, false);
    }
    items
}
