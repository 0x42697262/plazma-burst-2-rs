//! Recorded values: binary64 numbers as 16 hex digits, booleans, strings,
//! `["undefined"]`, `null`, arrays and objects; and the typed places of
//! the game state they load into.

use pb2_game::contact::Hit;
use pb2_game::last_shot_by_gun::LastShotByGun;
use pb2_game::level_variables::{Inherited, VariableValue};
use pb2_game::number_array::NumberArray;
use pb2_game::region::UseTarget;
use pb2_game::script_value::ScriptValue;
use serde_json::{Map, Value, json};
use std::error::Error;

pub(crate) type ReplayResult<Item> = Result<Item, Box<dyn Error>>;

pub(crate) fn field<'data>(object: &'data Value, key: &str) -> ReplayResult<&'data Value> {
    object
        .get(key)
        .ok_or_else(|| format!("missing {key}").into())
}

pub(crate) fn object(value: &Value) -> ReplayResult<&Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| format!("expected object, got {value}").into())
}

pub(crate) fn is_undefined(value: &Value) -> bool {
    value == &json!(["undefined"])
}

/// Whether a recorded string is a binary64 number.
pub(crate) fn is_number(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|text| text.len() == 16 && text.chars().all(|digit| digit.is_ascii_hexdigit()))
}

pub(crate) fn number(value: &Value) -> ReplayResult<f64> {
    if !is_number(value) {
        return Err(format!("expected binary64, got {value}").into());
    }
    Ok(f64::from_bits(u64::from_str_radix(
        value.as_str().unwrap_or_default(),
        16,
    )?))
}

pub(crate) fn flag(value: &Value) -> ReplayResult<bool> {
    value
        .as_bool()
        .ok_or_else(|| format!("expected boolean, got {value}").into())
}

pub(crate) fn hex(value: f64) -> Value {
    json!(format!("{:016x}", value.to_bits()))
}

pub(crate) fn script_value(value: &Value) -> ReplayResult<ScriptValue> {
    if let Some(found) = value.as_bool() {
        return Ok(ScriptValue::Boolean(found));
    }
    if is_undefined(value) {
        return Ok(ScriptValue::Undefined);
    }
    if value.is_null() {
        return Ok(ScriptValue::Null);
    }
    Ok(ScriptValue::Number(number(value)?))
}

pub(crate) fn script_json(value: ScriptValue) -> Value {
    match value {
        ScriptValue::Boolean(found) => json!(found),
        ScriptValue::Undefined => json!(["undefined"]),
        ScriptValue::Number(found) => hex(found),
        ScriptValue::Null => Value::Null,
    }
}

pub(crate) fn list<Item>(
    value: &Value,
    read: impl FnMut(&Value) -> ReplayResult<Item>,
) -> ReplayResult<Vec<Item>> {
    value
        .as_array()
        .ok_or_else(|| format!("expected array, got {value}"))?
        .iter()
        .map(read)
        .collect()
}

/// A typed place of the game state that a recorded value loads into.
#[derive(Debug)]
pub(crate) enum Slot<'target> {
    Number(&'target mut f64),
    Flag(&'target mut bool),
    /// A number that may be `undefined` (`None`).
    MaybeNumber(&'target mut Option<f64>),
    Text(&'target mut String),
    /// A text that may be `undefined` (`None`).
    MaybeText(&'target mut Option<String>),
    Script(&'target mut ScriptValue),
    Numbers(&'target mut Vec<f64>),
    /// An array of numbers with holes, which a sample gives as
    /// `undefined`; its properties that are no index are globals of their
    /// own (`crate::whole_frame::keyed_arrays`).
    NumberArray(&'target mut NumberArray),
    Flags(&'target mut Vec<bool>),
    Scripts(&'target mut Vec<ScriptValue>),
    Target(&'target mut UseTarget),
    Hit(&'target mut Hit),
    LastGun(&'target mut LastShotByGun),
    /// A value a level variable can hold, copied as it is: `undefined`, a
    /// number or a text (an array, whose identity a sample drops, is not
    /// loaded).
    Plain(&'target mut VariableValue),
    /// A list of such values.
    Plains(&'target mut Vec<VariableValue>),
}

/// A recorded value a level variable can hold that is no array or object:
/// `undefined`, a number, a text or a value of `Object.prototype`.
pub(crate) fn plain(value: &Value) -> ReplayResult<VariableValue> {
    Ok(match value {
        found if is_undefined(found) => VariableValue::Undefined,
        found if is_number(found) => VariableValue::Number(number(found)?),
        Value::String(text) => VariableValue::Text(text.clone()),
        found => inherited(found).ok_or_else(|| format!("expected a plain value, got {value}"))?,
    })
}

/// A value of `Object.prototype` as the sampler records it: a method as
/// `["function", name]`, the prototype as `["prototype"]`.
pub(crate) fn inherited(value: &Value) -> Option<VariableValue> {
    let list = value.as_array()?;
    match (list.first()?.as_str()?, list.get(1)) {
        ("function", Some(Value::String(name))) => match Inherited::of_name(name)? {
            Inherited::Method(found) => Some(VariableValue::Inherited(Inherited::Method(found))),
            Inherited::Prototype => None,
        },
        ("prototype", None) => Some(VariableValue::Inherited(Inherited::Prototype)),
        _ => None,
    }
}

/// [`inherited`] as the sampler records it.
pub(crate) fn inherited_json(value: Inherited) -> Value {
    match value {
        Inherited::Method(name) => json!(["function", name]),
        Inherited::Prototype => json!(["prototype"]),
    }
}

/// [`plain`] as a sample records it.
pub(crate) fn plain_json(value: &VariableValue) -> Value {
    match value {
        VariableValue::Undefined => json!(["undefined"]),
        VariableValue::Number(found) => hex(*found),
        VariableValue::Text(found) => json!(found.clone()),
        VariableValue::Array(found) => json!(["array", found.0]),
        VariableValue::Object(found) => json!(["object", found.0]),
        VariableValue::Inherited(found) => inherited_json(*found),
    }
}

/// The bits an `undefined` number loads as, a NaN no arithmetic makes:
/// read, it computes as `undefined` would, to NaN; left alone, it reads
/// back as `undefined`.
const UNDEFINED_NUMBER: u64 = 0x7ff8_dead_0000_0001;

/// Whether a value read back from a slot is the one an `undefined`
/// boolean, text or list leaves: `undefined` then stays `undefined`.
fn is_unwritten(value: &Value) -> bool {
    value == &Value::Bool(false) || value == &json!("") || value == &json!([])
}

/// A slot's value after the frame. A boolean, text or list loaded from
/// `undefined` holds `false`, `""` or `[]`, which stands for `undefined`
/// as much as for the value itself: it reads back as the recorded value
/// after the frame where that is either.
pub(crate) fn dump_slot_over(
    slot: Slot<'_>,
    before: Option<&Value>,
    after: Option<&Value>,
) -> Value {
    let dumped = dump_slot(slot);
    if before.is_some_and(is_undefined) && is_unwritten(&dumped) {
        return match after {
            Some(found) if is_undefined(found) || found == &dumped => found.clone(),
            _ => json!(["undefined"]),
        };
    }
    dumped
}

pub(crate) fn load_slot(slot: Slot<'_>, value: &Value) -> ReplayResult<()> {
    match slot {
        Slot::Number(target) if is_undefined(value) => *target = f64::from_bits(UNDEFINED_NUMBER),
        Slot::Number(target) => *target = number(value)?,
        Slot::Flag(_)
        | Slot::Text(_)
        | Slot::Numbers(_)
        | Slot::NumberArray(_)
        | Slot::Flags(_)
        | Slot::Scripts(_)
            if is_undefined(value) => {}
        Slot::Flag(target) => *target = flag(value)?,
        Slot::MaybeNumber(target) if is_undefined(value) => *target = None,
        Slot::MaybeNumber(target) => *target = Some(number(value)?),
        Slot::MaybeText(target) if is_undefined(value) => *target = None,
        Slot::MaybeText(target) => {
            *target = Some(
                value
                    .as_str()
                    .ok_or_else(|| format!("expected text, got {value}"))?
                    .to_owned(),
            );
        }
        Slot::Text(target) => value
            .as_str()
            .ok_or_else(|| format!("expected text, got {value}"))?
            .clone_into(target),
        Slot::Script(target) => *target = script_value(value)?,
        Slot::Numbers(target) => *target = list(value, number)?,
        Slot::NumberArray(target) => {
            target.clear();
            let items = value
                .as_array()
                .ok_or_else(|| format!("expected array, got {value}"))?;
            for (index, item) in items.iter().enumerate() {
                if !is_undefined(item) {
                    target.store_element(u32::try_from(index)?, number(item)?);
                }
            }
        }
        Slot::Flags(target) => *target = list(value, flag)?,
        Slot::Scripts(target) => *target = list(value, script_value)?,
        Slot::Target(target) => {
            *target = match value {
                Value::String(text) if !is_number(value) => UseTarget::Name(text.clone()),
                _ => UseTarget::Index(number(value)?),
            };
        }
        Slot::Hit(target) => {
            *target = match value {
                Value::String(text) if !is_number(value) => Hit::Name(text.clone()),
                _ => Hit::Number(number(value)?),
            };
        }
        Slot::LastGun(target) => {
            *target = match value {
                Value::String(text) if !is_number(value) => {
                    LastShotByGun::Text(Box::leak(text.clone().into_boxed_str()))
                }
                _ => LastShotByGun::Number(number(value)?),
            };
        }
        Slot::Plain(target) => *target = plain(value)?,
        Slot::Plains(target) => *target = list(value, plain)?,
    }
    Ok(())
}

pub(crate) fn dump_slot(slot: Slot<'_>) -> Value {
    match slot {
        Slot::Number(target) if target.to_bits() == UNDEFINED_NUMBER => json!(["undefined"]),
        Slot::Number(target) => hex(*target),
        Slot::Flag(target) => json!(*target),
        Slot::MaybeNumber(target) => target.map_or_else(|| json!(["undefined"]), hex),
        Slot::MaybeText(target) => target
            .as_ref()
            .map_or_else(|| json!(["undefined"]), |text| json!(text.clone())),
        Slot::Text(target) => json!(target.clone()),
        Slot::Script(target) => script_json(*target),
        Slot::Numbers(target) => Value::Array(target.iter().copied().map(hex).collect()),
        Slot::NumberArray(target) => Value::Array(
            (0..target.len())
                .map(|index| {
                    target
                        .element(index)
                        .map_or_else(|| json!(["undefined"]), hex)
                })
                .collect(),
        ),
        Slot::Flags(target) => json!(target.clone()),
        Slot::Scripts(target) => Value::Array(target.iter().copied().map(script_json).collect()),
        Slot::Target(target) => match target {
            UseTarget::Index(found) => hex(*found),
            UseTarget::Name(found) => json!(found.clone()),
        },
        Slot::Hit(target) => match target {
            Hit::Number(found) => hex(*found),
            Hit::Name(found) => json!(found.clone()),
        },
        Slot::LastGun(target) => match target {
            LastShotByGun::Number(found) => hex(*found),
            LastShotByGun::Text(found) => json!(*found),
        },
        Slot::Plain(target) => plain_json(target),
        Slot::Plains(target) => Value::Array(target.iter().map(plain_json).collect()),
    }
}
