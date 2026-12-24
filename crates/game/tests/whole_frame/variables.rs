//! The level's variables `level_variables` (`$ррAН`) as the samples record
//! them. A sample copies each object a variable holds, which drops which
//! variables hold the same array; `replay-values.ts` adds
//! `level_variable_aliases`, which names for each variable holding an
//! object the first name, in text order, of the variables holding the
//! same one, and this module loads one array for each and compares the
//! same names after the call.
use crate::whole_frame::values::{ReplayResult, hex, is_number, is_undefined, number, object};
use pb2_game::level_variables::{ArrayId, LevelVariables, VariableValue};
use serde_json::{Map, Value, json};

/// The global replay-values.ts adds beside `level_variables`.
pub(crate) const ALIASES: &str = "level_variable_aliases";

/// A recorded value that is no array.
fn plain_value(value: &Value) -> ReplayResult<VariableValue> {
    if is_undefined(value) {
        return Ok(VariableValue::Undefined);
    }
    if is_number(value) {
        return Ok(VariableValue::Number(number(value)?));
    }
    let text = value
        .as_str()
        .ok_or_else(|| format!("a level variable holds {value}"))?;
    Ok(VariableValue::Text(text.to_owned()))
}

/// The texts of a recorded array: the actions put nothing else into one.
fn elements(value: &[Value]) -> ReplayResult<Vec<String>> {
    value
        .iter()
        .map(|element| {
            element
                .as_str()
                .filter(|_| !is_number(element))
                .map(str::to_owned)
                .ok_or_else(|| format!("a level variable's array holds {element}").into())
        })
        .collect()
}

/// Load `level_variables` from `value`, each array once for the variables
/// `aliases` (the recorded [`ALIASES`]) name together. A variable holds an
/// array only where `aliases` names it: `undefined` is recorded as
/// `["undefined"]`, as an array of that one text is.
pub(crate) fn load(value: &Value, aliases: Option<&Value>) -> ReplayResult<LevelVariables> {
    let recorded = object(value)?;
    let aliases = aliases.map(object).transpose()?;
    let mut variables = LevelVariables::default();
    let mut made: Map<String, Value> = Map::new();
    let mut properties = Vec::new();
    for (name, recorded_value) in recorded {
        let first = aliases
            .and_then(|found| found.get(name))
            .and_then(Value::as_str);
        let (Some(first), Some(array)) = (first, recorded_value.as_array()) else {
            properties.push((name.clone(), plain_value(recorded_value)?));
            continue;
        };
        let id = if let Some(Value::Number(known)) = made.get(first) {
            ArrayId(usize::try_from(known.as_u64().ok_or("array id")?)?)
        } else {
            let id = variables.new_array(elements(array)?);
            made.insert(first.to_owned(), json!(id.0));
            id
        };
        properties.push((name.clone(), VariableValue::Array(id)));
    }
    let arrays = variables.arrays;
    let mut loaded = LevelVariables::loaded(properties);
    loaded.arrays = arrays;
    Ok(loaded)
}

/// `level_variables` after the call: an array as its texts.
pub(crate) fn dump(variables: &LevelVariables) -> Value {
    Value::Object(
        variables
            .properties
            .iter()
            .map(|variable| {
                let value = match &variable.value {
                    VariableValue::Undefined => json!(["undefined"]),
                    VariableValue::Number(found) => hex(*found),
                    VariableValue::Text(found) => json!(found),
                    VariableValue::Array(id) => json!(
                        variables
                            .arrays
                            .get(id.0)
                            .map(|array| array.elements.clone())
                            .unwrap_or_default()
                    ),
                };
                (variable.name.clone(), value)
            })
            .collect(),
    )
}

/// [`ALIASES`] after the call: for each variable holding an array, the
/// first name, in text order, of the variables holding the same one.
pub(crate) fn dump_aliases(variables: &LevelVariables) -> Value {
    let holders: Vec<(ArrayId, &str)> = variables
        .properties
        .iter()
        .filter_map(|variable| match variable.value {
            VariableValue::Array(id) => Some((id, variable.name.as_str())),
            VariableValue::Undefined | VariableValue::Number(_) | VariableValue::Text(_) => None,
        })
        .collect();
    let mut aliases = Map::new();
    for (id, name) in &holders {
        let first = holders
            .iter()
            .filter(|(other, _)| other == id)
            .map(|(_, holder)| *holder)
            .min()
            .unwrap_or(name);
        aliases.insert((*name).to_owned(), json!(first));
    }
    Value::Object(aliases)
}
