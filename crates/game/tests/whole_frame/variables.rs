//! The level's variables `level_variables` as the samples record them. A
//! sample copies each object a variable holds, which drops which variables
//! hold the same array; `replay-values.ts` adds `level_variable_aliases`,
//! which names for each variable holding an object the first name, in text
//! order, of the variables holding the same one, and this module loads one
//! array (or plain object) for each and compares the same names after the
//! call. A plain object is recorded as its properties by name.
use crate::whole_frame::trigger_sprites::{own_key, recorded_key};
use crate::whole_frame::values::{ReplayResult, hex, is_number, is_undefined, number, object};
use pb2_game::level_variables::{
    ArrayId, Field, LevelVariable, LevelVariables, ObjectId, PlainObject, VariableValue,
};
use serde_json::{Map, Value, json};

/// The global replay-values.ts adds beside `level_variables`.
pub(crate) const ALIASES: &str = "level_variable_aliases";

/// The global replay-values.ts adds beside `carried_values`: for each
/// carried value holding an object, `level:<name>` with the first level
/// variable holding the same one, else `carried:<name>` with the first
/// carried key holding it.
pub(crate) const CARRIED_ALIASES: &str = "carried_value_aliases";

/// The prefix of a [`CARRIED_ALIASES`] entry that names a level variable.
const LEVEL_ALIAS: &str = "level:";

/// A recorded value that is no array.
fn plain_value(value: &Value) -> ReplayResult<VariableValue> {
    if is_undefined(value) {
        return Ok(VariableValue::Undefined);
    }
    if is_number(value) {
        return Ok(VariableValue::Number(number(value)?));
    }
    if let Some(inherited) = crate::whole_frame::values::inherited(value) {
        return Ok(inherited);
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

/// The start of the globals that record a property case 383's sprite
/// cases can give `Object.prototype` (`Object.prototype.x`, …).
pub(crate) const OBJECT_PROTOTYPE: &str = "Object.prototype.";

/// Load the global `name` (`Object.prototype.<property>`): a number the
/// page gave `Object.prototype`, or `undefined` for none. A sample does not
/// record the order the properties were added in: they are added in the
/// order of the sample's globals.
pub(crate) fn load_object_prototype(
    game: &mut crate::whole_frame::Game,
    name: &str,
    value: &Value,
) -> ReplayResult<()> {
    let property = name
        .strip_prefix(OBJECT_PROTOTYPE)
        .ok_or("prototype global")?;
    let added = &mut game.state.level_variables.object_prototype;
    added.retain(|(key, _)| key != property);
    if !crate::whole_frame::values::is_undefined(value) {
        added.push((property.to_owned(), plain_value(value)?));
    }
    Ok(())
}

/// The global `name` (`Object.prototype.<property>`) after the call.
pub(crate) fn dump_object_prototype(game: &crate::whole_frame::Game, name: &str) -> Value {
    let property = name.strip_prefix(OBJECT_PROTOTYPE).unwrap_or(name);
    game.state
        .level_variables
        .object_prototype
        .iter()
        .find(|(key, _)| key == property)
        .map_or_else(|| json!(["undefined"]), |(_, value)| simple_value(value))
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
        if let (Some(first), Some(fields)) = (first, recorded_value.as_object()) {
            let id = if let Some(Value::Array(known)) = made.get(first) {
                ObjectId(usize::try_from(
                    known.first().and_then(Value::as_u64).ok_or("object id")?,
                )?)
            } else {
                let id = variables.new_object(plain_object(fields)?);
                made.insert(first.to_owned(), json!([id.0]));
                id
            };
            properties.push((own_key(name), VariableValue::Object(id)));
            continue;
        }
        let (Some(first), Some(array)) = (first, recorded_value.as_array()) else {
            properties.push((own_key(name), plain_value(recorded_value)?));
            continue;
        };
        let id = if let Some(Value::Number(known)) = made.get(first) {
            ArrayId(usize::try_from(known.as_u64().ok_or("array id")?)?)
        } else {
            let id = variables.new_array(elements(array)?);
            made.insert(first.to_owned(), json!(id.0));
            id
        };
        properties.push((own_key(name), VariableValue::Array(id)));
    }
    let arrays = variables.arrays;
    let objects = variables.objects;
    let mut loaded = LevelVariables::loaded(properties);
    loaded.arrays = arrays;
    loaded.objects = objects;
    Ok(loaded)
}

/// A recorded plain object: each property in a field as
/// [`Field::loaded`] gives it.
fn plain_object(fields: &Map<String, Value>) -> ReplayResult<PlainObject> {
    let properties = fields
        .iter()
        .map(|(name, value)| {
            let value = plain_value(value)?;
            Ok(LevelVariable {
                name: name.clone(),
                field: Some(Field::loaded(&value)),
                value,
            })
        })
        .collect::<ReplayResult<Vec<_>>>()?;
    Ok(PlainObject {
        properties,
        is_dictionary: false,
        map: 0,
        prototype: None,
        is_literal_shape: false,
    })
}

/// A plain object as the samples record it: each property by name.
fn object_value(variables: &LevelVariables, id: ObjectId) -> Value {
    let properties = variables
        .objects
        .get(id.0)
        .map(|object| object.properties.as_slice())
        .unwrap_or_default();
    Value::Object(
        properties
            .iter()
            .map(|property| (property.name.clone(), simple_value(&property.value)))
            .collect(),
    )
}

/// A value that is no array or object as the samples record it.
fn simple_value(value: &VariableValue) -> Value {
    match value {
        VariableValue::Undefined => json!(["undefined"]),
        VariableValue::Number(found) => hex(*found),
        VariableValue::Text(found) => json!(found),
        VariableValue::Array(found) => json!(["array", found.0]),
        VariableValue::Object(found) => json!(["object", found.0]),
        VariableValue::Inherited(found) => crate::whole_frame::values::inherited_json(*found),
    }
}

/// `level_variables` after the call: an array as its texts.
pub(crate) fn dump(variables: &LevelVariables) -> Value {
    dump_in(variables, variables)
}

/// `carried_values` after the call, whose arrays and objects are those of
/// the level's variables (`heap`).
pub(crate) fn dump_in(variables: &LevelVariables, heap: &LevelVariables) -> Value {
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
                        heap.arrays
                            .get(id.0)
                            .map(|array| array.elements.clone())
                            .unwrap_or_default()
                    ),
                    VariableValue::Object(id) => object_value(heap, *id),
                    VariableValue::Inherited(found) => {
                        crate::whole_frame::values::inherited_json(*found)
                    }
                };
                (recorded_key(&variable.name), value)
            })
            .collect(),
    )
}

/// What a variable holds by reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    /// An array.
    Array(ArrayId),
    /// A plain object.
    Object(ObjectId),
}

/// [`ALIASES`] after the call: for each variable holding an array, the
/// first name, in text order, of the variables holding the same one.
pub(crate) fn dump_aliases(variables: &LevelVariables) -> Value {
    let holders: Vec<(Held, &str)> = variables
        .properties
        .iter()
        .filter_map(|variable| match variable.value {
            VariableValue::Array(id) => Some((Held::Array(id), variable.name.as_str())),
            VariableValue::Object(id) => Some((Held::Object(id), variable.name.as_str())),
            VariableValue::Undefined
            | VariableValue::Number(_)
            | VariableValue::Text(_)
            | VariableValue::Inherited(_) => None,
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

/// Moves the arrays and objects the loaded `carried_values` hold into the
/// level's variables, where the game keeps them: a carried value
/// [`CARRIED_ALIASES`] names with a level variable holds that variable's
/// value, the others one new array or object per group.
pub(crate) fn share_carried(
    carried: &mut LevelVariables,
    level: &mut LevelVariables,
    aliases: Option<&Value>,
) -> ReplayResult<()> {
    let aliases = aliases.map(object).transpose()?;
    let mut moved: Map<String, Value> = Map::new();
    let own_arrays = core::mem::take(&mut carried.arrays);
    let own_objects = core::mem::take(&mut carried.objects);
    for property in &mut carried.properties {
        let alias = aliases
            .and_then(|found| found.get(&property.name))
            .and_then(Value::as_str);
        let Some(alias) = alias else {
            continue;
        };
        if let Some(name) = alias.strip_prefix(LEVEL_ALIAS) {
            property.value = level
                .properties
                .iter()
                .find(|variable| variable.name == name)
                .map(|variable| variable.value.clone())
                .ok_or_else(|| format!("no level variable {name} for a carried value"))?;
            continue;
        }
        if let Some(Value::Number(known)) = moved.get(alias) {
            let id = usize::try_from(known.as_u64().ok_or("moved id")?)?;
            property.value = match property.value {
                VariableValue::Array(_) => VariableValue::Array(ArrayId(id)),
                VariableValue::Object(_) => VariableValue::Object(ObjectId(id)),
                VariableValue::Undefined
                | VariableValue::Number(_)
                | VariableValue::Text(_)
                | VariableValue::Inherited(_) => {
                    continue;
                }
            };
            continue;
        }
        match property.value {
            VariableValue::Array(id) => {
                let array = own_arrays.get(id.0).ok_or("carried array")?;
                let new_id = level.new_array(array.elements.clone());
                moved.insert(alias.to_owned(), json!(new_id.0));
                property.value = VariableValue::Array(new_id);
            }
            VariableValue::Object(id) => {
                let found = own_objects.get(id.0).ok_or("carried object")?;
                let new_id = level.new_object(found.clone());
                moved.insert(alias.to_owned(), json!(new_id.0));
                property.value = VariableValue::Object(new_id);
            }
            VariableValue::Undefined
            | VariableValue::Number(_)
            | VariableValue::Text(_)
            | VariableValue::Inherited(_) => {}
        }
    }
    Ok(())
}

/// [`CARRIED_ALIASES`] after the call, from the level's variables `level`.
pub(crate) fn dump_carried_aliases(carried: &LevelVariables, level: &LevelVariables) -> Value {
    let held = |value: &VariableValue| match value {
        VariableValue::Array(id) => Some(Held::Array(*id)),
        VariableValue::Object(id) => Some(Held::Object(*id)),
        VariableValue::Undefined
        | VariableValue::Number(_)
        | VariableValue::Text(_)
        | VariableValue::Inherited(_) => None,
    };
    let mut aliases = Map::new();
    for property in &carried.properties {
        let Some(id) = held(&property.value) else {
            continue;
        };
        let level_name = level
            .properties
            .iter()
            .filter(|variable| held(&variable.value) == Some(id))
            .map(|variable| variable.name.as_str())
            .min();
        let first_carried = carried
            .properties
            .iter()
            .filter(|other| held(&other.value) == Some(id))
            .map(|other| other.name.as_str())
            .min()
            .unwrap_or(&property.name);
        let alias = level_name.map_or_else(
            || format!("carried:{first_carried}"),
            |name| format!("{LEVEL_ALIAS}{name}"),
        );
        aliases.insert(property.name.clone(), json!(alias));
    }
    Value::Object(aliases)
}
