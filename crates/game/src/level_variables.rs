//! The level's variables `level_variables` (`$ррAН`, frame2.js:14880):
//! a plain object the map loader empties (frame2.js:10572) and the
//! trigger actions fill (game/scripts/actions.js). `set_hint` puts a text
//! through `replace_with_variables`, which writes each variable's value
//! in place of its name.
//!
//! # Not modeled
//! A NaN an action stores keeps the bits it was computed with. V8 keeps
//! them in a property whose field takes any value (`-"abc"`, `fff8…`, in
//! a variable that held a text: `v_negtext`, target/custom-trigger3), but
//! a field V8 keeps as a double, such as a new variable's first number,
//! reads back as the canonical NaN `7ff8000000000000`: `1-undefined`
//! stored in a new variable by case 153 (target/custom-trigger13,
//! `values#1`; the same for `+`, `-`, `*` and negation in a probe of the
//! pinned browser), where this crate keeps `fffefffffff6ffff`. Which
//! fields are doubles follows the hidden classes' field representations,
//! shared by every object built the same way, which no sample records.
use crate::contact::State;
use crate::number_text::number_to_string;
use crate::script_text::parse_float;
use crate::script_value::string_to_number;
use alloc::string::String;
use alloc::vec::Vec;

/// A value a trigger action stores in a level variable: `undefined`, a
/// number or a text (game/scripts/actions.js).
#[derive(Debug, Clone, PartialEq)]
pub enum VariableValue {
    /// `undefined`: what a variable that does not exist, or a target that
    /// is a hole, gives.
    Undefined,
    /// A number, written as `String(number)` gives it.
    Number(f64),
    /// A text.
    Text(String),
}

/// The separator `join` takes for `undefined`.
///
/// Original: ECMA-262 `Array.prototype.join`, step 3
const DEFAULT_SEPARATOR: &str = ",";

/// The properties a plain object inherits from `Object.prototype`: a
/// variable of one of these names that the object does not own reads a
/// function, or the prototype for `__proto__`.
///
/// Original: ECMA-262 `Object.prototype` and Annex B
const INHERITED_NAMES: [&str; 12] = [
    "constructor",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "__proto__",
    "toLocaleString",
];

/// `__proto__`, whose setter ignores a value that is not an object, so
/// that assigning a number, a text or `undefined` to it changes nothing.
///
/// Original: ECMA-262 Annex B `Object.prototype.__proto__`
const PROTOTYPE_NAME: &str = "__proto__";

impl VariableValue {
    /// The value as `join` writes it between parts: `String(value)`, and
    /// `","` for `undefined`.
    fn to_separator(&self) -> String {
        match self {
            Self::Undefined => String::from(DEFAULT_SEPARATOR),
            Self::Number(found) => number_to_string(*found),
            Self::Text(found) => found.clone(),
        }
    }

    /// `String(value)`, which `""+value` gives too.
    #[must_use]
    pub fn to_text(&self) -> String {
        match self {
            Self::Undefined => String::from("undefined"),
            Self::Number(found) => number_to_string(*found),
            Self::Text(found) => found.clone(),
        }
    }

    /// `parseFloat(value)`: the value as text, then its leading number.
    #[must_use]
    pub fn parse_float(&self) -> f64 {
        match self {
            Self::Undefined => f64::NAN,
            Self::Number(found) => parse_float(&number_to_string(*found)),
            Self::Text(found) => parse_float(found),
        }
    }

    /// The number arithmetic reads, `Number(value)`: `undefined` is the
    /// pinned V8's NaN [`crate::script_value::UNDEFINED_NUMBER`].
    #[must_use]
    pub fn to_number(&self) -> f64 {
        match self {
            Self::Undefined => crate::script_value::UNDEFINED_NUMBER,
            Self::Number(found) => *found,
            Self::Text(found) => string_to_number(found),
        }
    }

    /// `value===other`: the same type and value, a NaN equal to nothing.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "The original compares exactly")]
    pub fn strictly_equals(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Undefined, Self::Undefined) => true,
            (Self::Number(first), Self::Number(second)) => first == second,
            (Self::Text(first), Self::Text(second)) => first == second,
            (
                Self::Undefined | Self::Number(_) | Self::Text(_),
                Self::Undefined | Self::Number(_) | Self::Text(_),
            ) => false,
        }
    }

    /// `value+number`: a text takes the number's text at its end,
    /// `undefined` gives NaN.
    #[must_use]
    pub fn plus_number(&self, number: f64) -> Self {
        match self {
            Self::Undefined => Self::Number(crate::script_value::UNDEFINED_NUMBER + number),
            Self::Number(found) => Self::Number(*found + number),
            Self::Text(found) => {
                let mut joined = found.clone();
                joined.push_str(&number_to_string(number));
                Self::Text(joined)
            }
        }
    }
}

/// `level_variables[name]`: the value of an own property, or `undefined`.
/// `None` where `name` is a property the object inherits from
/// `Object.prototype` (a function, or the prototype itself), which no
/// [`VariableValue`] holds.
#[must_use]
pub fn read_variable(variables: &[LevelVariable], name: &str) -> Option<VariableValue> {
    if let Some(found) = variables.iter().find(|variable| variable.name == name) {
        return Some(found.value.clone());
    }
    if INHERITED_NAMES.contains(&name) {
        return None;
    }
    Some(VariableValue::Undefined)
}

/// `level_variables[name]=value`: an own property keeps its place in the
/// order of properties, a new one comes last; `__proto__` is left alone.
pub fn write_variable(variables: &mut Vec<LevelVariable>, name: String, value: VariableValue) {
    if name == PROTOTYPE_NAME {
        return;
    }
    if let Some(found) = variables.iter_mut().find(|variable| variable.name == name) {
        found.value = value;
        return;
    }
    variables.push(LevelVariable { name, value });
}

/// One property of `level_variables`, in the order it was added.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelVariable {
    /// The property name.
    pub name: String,
    /// The property value.
    pub value: VariableValue,
}

/// Largest array index plus one, `2^32-1`: a property name that is the
/// canonical text of a smaller integer is an array index.
///
/// Original: ECMA-262 array index, 2^32 - 1
const ARRAY_INDEX_LIMIT: u64 = 4_294_967_295;

/// The property name is an array index: the canonical text of an integer
/// below `2^32-1`.
fn array_index(name: &str) -> Option<u64> {
    let is_digits = !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_digit());
    let is_canonical = name == "0" || !name.starts_with('0');
    if !is_digits || !is_canonical {
        return None;
    }
    name.parse::<u64>()
        .ok()
        .filter(|index| *index < ARRAY_INDEX_LIMIT)
}

/// The variables in the order `for(var key in level_variables)` visits
/// them: array indices ascending, then the other names in the order they
/// were added (ECMA-262 `OrdinaryOwnPropertyKeys`).
fn enumeration_order(variables: &[LevelVariable]) -> Vec<&LevelVariable> {
    let mut indexed: Vec<(u64, &LevelVariable)> = variables
        .iter()
        .filter_map(|variable| array_index(&variable.name).map(|index| (index, variable)))
        .collect();
    indexed.sort_by_key(|(index, _)| *index);
    let mut ordered: Vec<&LevelVariable> =
        indexed.into_iter().map(|(_, variable)| variable).collect();
    ordered.extend(
        variables
            .iter()
            .filter(|variable| array_index(&variable.name).is_none()),
    );
    ordered
}

/// The length of a text in UTF-16 code units, JavaScript's `length`.
fn utf16_length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text.split(separator).join(replacement)`.
///
/// # Quirk
/// An empty separator splits between UTF-16 code units; a character
/// outside the Basic Multilingual Plane split into two lone surrogates
/// cannot be held by a Rust [`String`] and becomes U+FFFD each.
fn split_join(text: &str, separator: &str, replacement: &str) -> String {
    if !separator.is_empty() {
        return text.replace(separator, replacement);
    }
    let replacement_units: Vec<u16> = replacement.encode_utf16().collect();
    let mut joined: Vec<u16> = Vec::new();
    for (position, unit) in text.encode_utf16().enumerate() {
        if position > 0 {
            joined.extend_from_slice(&replacement_units);
        }
        joined.push(unit);
    }
    String::from_utf16_lossy(&joined)
}

/// Replace the name of every level variable in `text` with its value,
/// the longer names first. The parameter is always a text here, so the
/// original's `if(typeof str!=="string") str+=""` (frame2.js:43648–43649)
/// never applies.
///
/// Original: `$рITАM`, game/scripts/frame2.js:43646–43687
/// Flash: `ReplaceWithVariables`
///
/// # Quirk
/// A found name is pushed once before the loop that inserts it before the
/// first shorter name (43656 and 43660–43673), so every found name is
/// listed twice; the second replacement finds nothing left to replace
/// unless a value holds the name.
#[must_use]
pub fn replace_with_variables(variables: &[LevelVariable], text: &str) -> String {
    let mut text = String::from(text);
    let mut found: Vec<&LevelVariable> = Vec::new();
    for variable in enumeration_order(variables) {
        if text.contains(variable.name.as_str()) {
            found.push(variable);
            let length = utf16_length(&variable.name);
            let mut is_added = false;
            let mut position = 0;
            while position < found.len() {
                let is_longer = found
                    .get(position)
                    .is_some_and(|listed| length > utf16_length(&listed.name));
                if is_longer {
                    found.insert(position, variable);
                    is_added = true;
                    break;
                }
                position += 1;
            }
            if !is_added {
                found.push(variable);
            }
        }
    }
    for variable in found {
        text = split_join(&text, &variable.name, &variable.value.to_separator());
    }
    text
}

/// Show `text` as the next hint: `current_hint` takes it with the level
/// variables written in.
///
/// Original: `$TНoIА`, game/scripts/frame2.js:43641–43644
/// Flash: `SetHint`
pub fn set_hint(state: &mut State, text: &str) {
    state.hint.current_hint = replace_with_variables(&state.level_variables, text);
}
