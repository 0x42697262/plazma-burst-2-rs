//! `decode_uid`: the index a `#` name stands for, or a number's text read
//! as a number.
use crate::map_load::LoadError;
use crate::map_load::level::{Level, MapText};
use crate::number_text::number_to_string;
use crate::region::UseTarget;
use crate::script_text::{parse_int, starts_with_unit};
use crate::site::Site;
use alloc::string::String;

/// The text an `undefined` or `null` uid becomes.
const NO_UID: &str = "-1";

/// `decode_uid(value)`: a `#` name that `push_synonym` kept is its index,
/// an unknown one stays text; a text that is an integer's own text is
/// the integer; anything else stays text.
///
/// # Errors
/// [`LoadError::Unrepresentable`] at `line` for a method, whose source
/// text `value + ""` gives and this crate does not hold.
pub(crate) fn decode_uid(
    level: &Level,
    value: &MapText,
    line: Site,
) -> Result<UseTarget, LoadError> {
    let text = match value {
        MapText::Undefined => String::from(NO_UID),
        MapText::Text(text) => text.clone(),
        MapText::Method => return Err(LoadError::Unrepresentable(line)),
    };
    Ok(decode_uid_text(level, text))
}

/// [`decode_uid`] of a value already decoded once, or read from the map
/// as a number: a number becomes its text first.
pub(crate) fn decode_use_target(level: &Level, value: &UseTarget) -> UseTarget {
    let text = match value {
        UseTarget::Index(number) => number_to_string(*number),
        UseTarget::Name(text) => text.clone(),
    };
    decode_uid_text(level, text)
}

/// The part of `decode_uid` after the value became text.
fn decode_uid_text(level: &Level, text: String) -> UseTarget {
    if starts_with_unit(&text, '#') {
        let found = level
            .synonym_uid
            .iter()
            .position(|known| *known == text)
            .and_then(|at| level.synonym_id.get(at));
        return match found {
            None => UseTarget::Name(text),
            Some(index) => UseTarget::Index(*index),
        };
    }
    let number = parse_int(&text);
    if number_to_string(number) == text {
        return UseTarget::Index(number);
    }
    UseTarget::Name(text)
}
