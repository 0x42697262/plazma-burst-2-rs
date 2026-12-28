//! The implicit global `color_filter`, the `ColorMatrixFilter` the color
//! filter cases make ([`pb2_game::trigger::filters::ColorFilter`]):
//! `undefined`, or an object whose `matrix` is an array of numbers or the
//! level variable's value it was made of. A sample copies the array a
//! variable shares with the filter; `replay-values.ts` adds
//! `color_filter_alias`, the first variable in text order that holds the
//! filter's matrix.
use crate::whole_frame::Game;
use crate::whole_frame::values::{ReplayResult, hex, is_number, is_undefined, list, number};
use pb2_game::level_variables::VariableValue;
use pb2_game::trigger::filters::{ColorFilter, FilterMatrix};
use serde_json::{Map, Value, json};

/// The global.
pub(crate) const COLOR_FILTER: &str = "color_filter";

/// The global replay-values.ts adds beside it.
pub(crate) const ALIAS: &str = "color_filter_alias";

/// The filter's matrix.
const MATRIX: &str = "matrix";

/// `isColorMatrixFilter`, which the constructor sets true and a sample
/// records where its keys list it.
const KIND_FLAG: &str = "isColorMatrixFilter";

/// The class's method `clone`, which a sample records as a function
/// where its keys list it.
const CLONE: &str = "clone";

/// The variable of `level_variables` named `name`.
fn variable<'game>(game: &'game Game, name: &str) -> Option<&'game VariableValue> {
    game.state
        .level_variables
        .properties
        .iter()
        .find(|property| property.name == name)
        .map(|property| &property.value)
}

/// Load the filter after `level_variables`, whose array its alias names.
pub(crate) fn load(game: &mut Game, input: &Map<String, Value>) -> ReplayResult<()> {
    let Some(recorded) = input.get(COLOR_FILTER) else {
        return Ok(());
    };
    if is_undefined(recorded) {
        game.state.color_filter = None;
        return Ok(());
    }
    let matrix = recorded
        .get(MATRIX)
        .ok_or("a color filter with no matrix")?;
    let shared = input
        .get(ALIAS)
        .and_then(Value::as_str)
        .and_then(|name| variable(game, name))
        .cloned();
    let loaded = match (shared, matrix) {
        (Some(value), _) => FilterMatrix::Value(value),
        (None, Value::Array(elements)) if elements.iter().all(is_number) => {
            FilterMatrix::Numbers(list(matrix, number)?)
        }
        (None, Value::Array(elements)) => {
            let texts = elements
                .iter()
                .map(|element| element.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .ok_or("a color filter's matrix of texts and numbers")?;
            let id = game.state.level_variables.new_array(texts);
            FilterMatrix::Value(VariableValue::Array(id))
        }
        (None, found) if is_number(found) => {
            FilterMatrix::Value(VariableValue::Number(number(found)?))
        }
        (None, Value::String(text)) => FilterMatrix::Value(VariableValue::Text(text.clone())),
        (None, found) if crate::whole_frame::values::inherited(found).is_some() => {
            FilterMatrix::Value(
                crate::whole_frame::values::inherited(found).ok_or("an inherited value")?,
            )
        }
        (None, found) => return Err(format!("a color filter's matrix {found}").into()),
    };
    game.state.color_filter = Some(ColorFilter { matrix: loaded });
    Ok(())
}

/// The filter's matrix as a sample records it.
fn matrix_json(game: &Game, matrix: &FilterMatrix) -> Value {
    match matrix {
        FilterMatrix::Numbers(numbers) => Value::Array(numbers.iter().copied().map(hex).collect()),
        FilterMatrix::Value(VariableValue::Array(id)) => json!(
            game.state
                .level_variables
                .arrays
                .get(id.0)
                .map(|array| array.elements.clone())
                .unwrap_or_default()
        ),
        FilterMatrix::Value(VariableValue::Number(found)) => hex(*found),
        FilterMatrix::Value(VariableValue::Text(found)) => json!(found),
        FilterMatrix::Value(VariableValue::Undefined) => json!(["undefined"]),
        FilterMatrix::Value(VariableValue::Object(found)) => json!(["object", found.0]),
        FilterMatrix::Value(VariableValue::Inherited(found)) => {
            crate::whole_frame::values::inherited_json(*found)
        }
    }
}

/// The filter and its alias after the call, where the sample records the
/// filter: its `matrix` over the recorded object.
pub(crate) fn dump(game: &Game, expected: &Map<String, Value>, actual: &mut Map<String, Value>) {
    if !actual.contains_key(COLOR_FILTER) && !expected.contains_key(COLOR_FILTER) {
        return;
    }
    let Some(filter) = game.state.color_filter.as_ref() else {
        actual.insert(COLOR_FILTER.to_owned(), json!(["undefined"]));
        actual.remove(ALIAS);
        return;
    };
    let mut fields = Map::new();
    let recorded = expected.get(COLOR_FILTER);
    for (key, value) in [(KIND_FLAG, json!(true)), (CLONE, json!(["function"]))] {
        if recorded.is_some_and(|found| found.get(key).is_some()) {
            fields.insert(key.to_owned(), value);
        }
    }
    fields.insert(MATRIX.to_owned(), matrix_json(game, &filter.matrix));
    actual.insert(COLOR_FILTER.to_owned(), Value::Object(fields));
    let alias = match &filter.matrix {
        FilterMatrix::Value(VariableValue::Array(id)) => {
            let mut names: Vec<&str> = game
                .state
                .level_variables
                .properties
                .iter()
                .filter(|property| property.value == VariableValue::Array(*id))
                .map(|property| property.name.as_str())
                .collect();
            names.sort_unstable();
            names.first().map(|name| json!(name))
        }
        FilterMatrix::Numbers(_) | FilterMatrix::Value(_) => None,
    };
    match alias {
        Some(name) => actual.insert(ALIAS.to_owned(), name),
        None => actual.remove(ALIAS),
    };
}
