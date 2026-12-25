//! Actions that make, read and fill arrays in the level's variables
//! (`$ррAН`, frame2.js:14880), and that search a variable's text or
//! array. A variable holds an array by reference
//! ([`crate::level_variables::VariableValue::Array`]): a copy of the
//! variable (case 125) holds the same array, and a `push` through one
//! name shows through the other.
use crate::level_variables::{ScriptArray, VariableValue, replace_with_variables, write_variable};
use crate::script_text::utf16_length;
use crate::script_value::string_to_number;
use crate::trigger::target::{Side, TargetValue, read};
use crate::trigger::variables::{name_of, variable};
use crate::trigger::{Action, Game, Stop};
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::js_floor;

/// What `indexOf` (actions.js:2573 and 2581) looks for in a variable's
/// text or array: the raw target B of case 149, or variable B's value in
/// case 150.
#[derive(Debug, Clone, Copy)]
enum Search<'value> {
    /// A target as the runner holds it.
    Target(&'value TargetValue),
    /// A variable's value.
    Variable(&'value VariableValue),
}

impl Search<'_> {
    /// `String(value)`, which `String.prototype.indexOf` searches for. A
    /// method, whose source text is not kept, stops at `line`.
    fn to_text(self, arrays: &[ScriptArray], line: u32) -> Result<String, Stop> {
        match self {
            Self::Target(target) => target.to_text().ok_or(Stop::Untranslated(line)),
            Self::Variable(value) => Ok(value.to_text(arrays)),
        }
    }

    /// `element===value` for an element of an array, which is a text.
    fn equals_text(self, element: &str) -> bool {
        match self {
            Self::Target(TargetValue::Text(text)) | Self::Variable(VariableValue::Text(text)) => {
                text == element
            }
            Self::Target(TargetValue::Undefined | TargetValue::Number(_) | TargetValue::Method)
            | Self::Variable(
                VariableValue::Undefined | VariableValue::Number(_) | VariableValue::Array(_),
            ) => false,
        }
    }
}

/// `value.indexOf(search)!==-1`: a text holds `String(search)`, an array
/// an element strictly equal to it. A number or `undefined`, which have
/// no `indexOf`, throw at `line`.
fn holds(
    value: &VariableValue,
    search: Search<'_>,
    arrays: &[ScriptArray],
    line: u32,
) -> Result<bool, Stop> {
    match value {
        VariableValue::Undefined | VariableValue::Number(_) => Err(Stop::Thrown(line)),
        VariableValue::Text(text) => Ok(text.contains(search.to_text(arrays, line)?.as_str())),
        VariableValue::Array(id) => {
            let array = arrays.get(id.0).ok_or(Stop::Untranslated(line))?;
            Ok(array
                .elements
                .iter()
                .any(|element| search.equals_text(element)))
        }
    }
}

/// What cases 149 and 150 store where the search finds its value, and
/// where not.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:2574–2576
const FOUND: (f64, f64) = (1.0, 0.0);

/// `if(holds) $ррAН[key]=1; else $ррAН[key]=0;` at `lines`: the store of
/// each branch is a store site of its own.
fn store_found(game: &mut Game, key: String, is_found: bool, lines: (u32, u32)) {
    if is_found {
        write_variable(game.state, lines.0, key, VariableValue::Number(FOUND.0));
    } else {
        write_variable(game.state, lines.1, key, VariableValue::Number(FOUND.1));
    }
}

/// Case 149: variable A becomes 1 where its text holds B, or its array
/// an element that is B, else 0. `key` and `$рpТlе` are `var` locals of
/// the runner.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2570–2577
pub(crate) fn find_target(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 2571)?;
    let second = read(game.level, action, Side::Second, 2572)?;
    let key = name_of(&first, 2573)?;
    let current = variable(game, &key, 2573)?;
    let is_found = holds(
        &current,
        Search::Target(&second),
        &game.state.level_variables.arrays,
        2573,
    )?;
    store_found(game, key, is_found, (2574, 2576));
    Ok(())
}

/// Case 150: variable A becomes 1 where its text holds variable B's
/// text, or its array an element that is variable B, else 0. `undefined`
/// throws before B is read, a number after. `key` and `$HMТTТ` are `var`
/// locals of the runner.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2578–2585
pub(crate) fn find_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 2579)?;
    let second = read(game.level, action, Side::Second, 2580)?;
    let key = name_of(&first, 2581)?;
    let current = variable(game, &key, 2581)?;
    if current == VariableValue::Undefined {
        return Err(Stop::Thrown(2581));
    }
    let searched_name = name_of(&second, 2581)?;
    let searched = variable(game, &searched_name, 2581)?;
    let is_found = holds(
        &current,
        Search::Variable(&searched),
        &game.state.level_variables.arrays,
        2581,
    )?;
    store_found(game, key, is_found, (2582, 2584));
    Ok(())
}

/// Case 151: variable A takes the length of variable B: the UTF-16 length
/// of a text, the number of elements of an array, `undefined` for a
/// number; `undefined` has no length and throws. `key` and `$HMТTТ` are
/// `var` locals of the runner.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2586–2591
pub(crate) fn set_length(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 2587)?;
    let second = read(game.level, action, Side::Second, 2588)?;
    let key = name_of(&first, 2590)?;
    let measured_name = name_of(&second, 2590)?;
    let measured = variable(game, &measured_name, 2590)?;
    let length = match &measured {
        VariableValue::Undefined => return Err(Stop::Thrown(2590)),
        VariableValue::Number(_) => VariableValue::Undefined,
        VariableValue::Text(text) => VariableValue::Number(count(utf16_length(text), 2590)?),
        VariableValue::Array(id) => {
            let array = game
                .state
                .level_variables
                .arrays
                .get(id.0)
                .ok_or(Stop::Untranslated(2590))?;
            VariableValue::Number(count(array.elements.len(), 2590)?)
        }
    };
    write_variable(game.state, 2590, key, length);
    Ok(())
}

/// A length as the number JavaScript gives it.
fn count(length: usize, line: u32) -> Result<f64, Stop> {
    u32::try_from(length)
        .map(f64::from)
        .map_err(|_| Stop::Untranslated(line))
}

/// `text.split(separator)` with no limit: `undefined` keeps the whole
/// text, an empty separator splits between UTF-16 code units (an empty
/// text gives no part), any other an empty text into one empty part and
/// a text at each occurrence. A method, whose source text is not kept,
/// stops at `line`.
///
/// Original: ECMA-262 `String.prototype.split`
///
/// # Quirk
/// A character outside the Basic Multilingual Plane split into two lone
/// surrogates cannot be held by a Rust [`String`] and becomes U+FFFD
/// each, as in [`crate::level_variables::replace_with_variables`].
fn split(text: &str, separator: &TargetValue, line: u32) -> Result<Vec<String>, Stop> {
    let separator = match separator {
        TargetValue::Undefined => return Ok(Vec::from([String::from(text)])),
        TargetValue::Method => return Err(Stop::Untranslated(line)),
        TargetValue::Number(_) | TargetValue::Text(_) => {
            separator.to_text().ok_or(Stop::Untranslated(line))?
        }
    };
    if separator.is_empty() {
        return Ok(text
            .encode_utf16()
            .map(|unit| String::from_utf16_lossy(&[unit]))
            .collect());
    }
    if text.is_empty() {
        return Ok(Vec::from([String::new()]));
    }
    Ok(text.split(separator.as_str()).map(String::from).collect())
}

/// Case 349: variable A becomes the array of the parts of its text split
/// at B. A number, `undefined` or an array has no `split` and throws. A
/// and B are the values the runner read before the `switch`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4373–4375
pub(crate) fn split_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let name = name_of(&targets.0, 4374)?;
    let current = variable(game, &name, 4374)?;
    let VariableValue::Text(text) = current else {
        return Err(Stop::Thrown(4374));
    };
    let parts = split(&text, &targets.1, 4374)?;
    let id = game.state.level_variables.new_array(parts);
    write_variable(game.state, 4374, name, VariableValue::Array(id));
    Ok(())
}

/// Case 350: variable A becomes its element at index
/// `Math.floor(B with the variables written in)`: a text's UTF-16 code
/// unit, an array's element, or `undefined` past either end, at an index
/// that is no integer and for a number. `undefined` has no elements and
/// throws. A and B are the values the runner read before the `switch`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4376–4378
pub(crate) fn take_element(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let name = name_of(&targets.0, 4377)?;
    let current = variable(game, &name, 4377)?;
    let raw = targets.1.to_text().ok_or(Stop::Untranslated(4377))?;
    let replaced = replace_with_variables(&game.state.level_variables, &raw);
    let index = js_floor(string_to_number(&replaced));
    let element = match &current {
        VariableValue::Undefined => return Err(Stop::Thrown(4377)),
        VariableValue::Number(_) => VariableValue::Undefined,
        VariableValue::Text(text) => code_unit(text, index),
        VariableValue::Array(id) => game
            .state
            .level_variables
            .arrays
            .get(id.0)
            .and_then(|array| array.elements.get(crate::atom::slot(index)?))
            .map_or(VariableValue::Undefined, |found| {
                VariableValue::Text(found.clone())
            }),
    };
    write_variable(game.state, 4377, name, element);
    Ok(())
}

/// `text[index]`: the UTF-16 code unit at `index` as a text, `undefined`
/// where `index` names none.
///
/// # Quirk
/// A lone surrogate cannot be held by a Rust [`String`] and becomes
/// U+FFFD.
fn code_unit(text: &str, index: f64) -> VariableValue {
    crate::atom::slot(index)
        .and_then(|at| text.encode_utf16().nth(at))
        .map_or(VariableValue::Undefined, |unit| {
            VariableValue::Text(String::from_utf16_lossy(&[unit]))
        })
}

/// Case 352: B with the variables written in is pushed onto variable
/// A's array. A text, a number or `undefined` has no `push` and throws.
/// A and B are the values the runner read before the `switch`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4401–4403
pub(crate) fn push_text(game: &mut Game, targets: &(TargetValue, TargetValue)) -> Result<(), Stop> {
    let name = name_of(&targets.0, 4402)?;
    let current = variable(game, &name, 4402)?;
    if current == VariableValue::Undefined {
        return Err(Stop::Thrown(4402));
    }
    let raw = targets.1.to_text().ok_or(Stop::Untranslated(4402))?;
    let replaced = replace_with_variables(&game.state.level_variables, &raw);
    let VariableValue::Array(id) = current else {
        return Err(Stop::Thrown(4402));
    };
    let array = game
        .state
        .level_variables
        .arrays
        .get_mut(id.0)
        .ok_or(Stop::Untranslated(4402))?;
    array.elements.push(replaced);
    Ok(())
}

/// Case 354: variable A takes a new empty array. A is the value the
/// runner read before the `switch`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4408–4410
pub(crate) fn make_array(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let name = name_of(&targets.0, 4409)?;
    let id = game.state.level_variables.new_array(Vec::new());
    write_variable(game.state, 4409, name, VariableValue::Array(id));
    Ok(())
}

/// Case 372: variable B's text or array loses its first `Math.floor(A)`
/// code units or elements where that is above 0, else keeps all but its
/// last `-Math.floor(A)` (`slice(0, length-(-A))`; NaN keeps none): a
/// text gives a text, an array a new array. A number or `undefined` has
/// no `slice` and throws. A and B are the values the runner read before
/// the `switch`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4543–4549
pub(crate) fn slice_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let count = js_floor(targets.0.to_number());
    let is_from_start = count > 0.0;
    let line = if is_from_start {
        4545
    } else {
        4547
    };
    let name = name_of(&targets.1, line)?;
    let current = variable(game, &name, line)?;
    let length = match &current {
        VariableValue::Text(text) => utf16_length(text),
        VariableValue::Array(id) => game
            .state
            .level_variables
            .arrays
            .get(id.0)
            .map_or(0, |array| array.elements.len()),
        VariableValue::Undefined | VariableValue::Number(_) => return Err(Stop::Thrown(line)),
    };
    let size = crate::atom::index_value(length).ok_or(Stop::Untranslated(line))?;
    let (start, end) = if is_from_start {
        (count, size)
    } else {
        (0.0, size - -count)
    };
    let from = slice_position(start, size).ok_or(Stop::Untranslated(line))?;
    let to = slice_position(end, size)
        .ok_or(Stop::Untranslated(line))?
        .max(from);
    let sliced = match current {
        VariableValue::Text(text) => {
            let units: Vec<u16> = text.encode_utf16().skip(from).take(to - from).collect();
            VariableValue::Text(String::from_utf16_lossy(&units))
        }
        VariableValue::Array(id) => {
            let elements = game
                .state
                .level_variables
                .arrays
                .get(id.0)
                .map(|array| {
                    array
                        .elements
                        .iter()
                        .skip(from)
                        .take(to - from)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            VariableValue::Array(game.state.level_variables.new_array(elements))
        }
        VariableValue::Undefined | VariableValue::Number(_) => return Err(Stop::Thrown(line)),
    };
    write_variable(game.state, line, name, sliced);
    Ok(())
}

/// The place `slice` takes for a relative index of a text or array of
/// `size`: NaN is 0, one below 0 counts from the end, none passes either
/// end (ECMA-262 `ToIntegerOrInfinity` of a whole number).
fn slice_position(index: f64, size: f64) -> Option<usize> {
    let whole = if index.is_nan() {
        0.0
    } else {
        index
    };
    let clamped = if whole < 0.0 {
        (size + whole).max(0.0)
    } else {
        whole.min(size)
    };
    crate::atom::slot(clamped)
}
