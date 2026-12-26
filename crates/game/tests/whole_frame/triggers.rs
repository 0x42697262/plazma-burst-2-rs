//! The triggers and timers of a sample. A trigger is one object of the
//! original that this crate keeps twice: its switches `enabledd` and
//! `maxcalls` in [`World::triggers`] and its actions in
//! [`Level::triggers`]; a timer keeps its running values in
//! [`World::timers`] and its starting values in [`Level::timers`]. One
//! recorded object loads into both, and after the call each recorded
//! property is read back from the copy that holds it.
//!
//! [`World::triggers`]: pb2_game::atom::World::triggers
//! [`World::timers`]: pb2_game::atom::World::timers
//! [`Level::triggers`]: pb2_game::map_load::level::Level::triggers
//! [`Level::timers`]: pb2_game::map_load::level::Level::timers

use crate::whole_frame::Game;
use crate::whole_frame::values::{
    ReplayResult, Slot, dump_slot_over, flag, hex, is_number, is_undefined, list, load_slot,
    number, object,
};
use pb2_game::map_load::level::{ActionTarget, MapText, TimerRecord, TriggerRecord};
use pb2_game::region::{Timer, Trigger, UseTarget};
use serde_json::{Map, Value, json};

/// `execute`: run once when the map starts.
const EXECUTE: &str = "@execute";
/// `start_maxcalls`: the starting `maxcalls`.
const START_MAXCALLS: &str = "@start_maxcalls";
/// `action_types`: the action types.
const ACTION_TYPES: &str = "@action_types";
/// `start_delay`: a timer's starting `ddelay`.
const START_DELAY: &str = "@start_delay";

/// `region_call_flag`, which the actions that start a region's trigger
/// write.
const REGION_CALL_FLAG: &str = "@region_call_flag";

/// Whether a recorded list element is an absent element.
fn is_absent(value: &Value) -> bool {
    value.is_null() || is_undefined(value)
}

/// A trigger's switches.
fn trigger_slot<'target>(trigger: &'target mut Trigger, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "enabledd" => Slot::Flag(&mut trigger.enabledd),
        "maxcalls" => Slot::Number(&mut trigger.maxcalls),
        _ => return None,
    })
}

/// A timer's running values.
fn timer_slot<'target>(timer: &'target mut Timer, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "enabledd" => Slot::Flag(&mut timer.enabledd),
        "maxcalls" => Slot::Number(&mut timer.maxcalls),
        "ticknew" => Slot::Number(&mut timer.ticknew),
        "ddelay" => Slot::Number(&mut timer.ddelay),
        "actions_target" => Slot::Target(&mut timer.actions_target),
        _ => return None,
    })
}

/// A timer's starting values.
fn timer_record_slot<'target>(
    record: &'target mut TimerRecord,
    key: &str,
) -> Option<Slot<'target>> {
    Some(match key {
        "s_enabledd" => Slot::Flag(&mut record.s_enabledd),
        START_MAXCALLS => Slot::Number(&mut record.start_maxcalls),
        START_DELAY => Slot::Number(&mut record.start_delay),
        _ => return None,
    })
}

/// An action's target: a number or a text, both decoded by the loader.
fn action_target(value: &Value) -> ReplayResult<ActionTarget> {
    Ok(ActionTarget::Decoded(match value {
        Value::String(text) if !is_number(value) => UseTarget::Name(text.clone()),
        _ => UseTarget::Index(number(value)?),
    }))
}

/// An action's target as recorded.
fn action_target_json(target: &ActionTarget) -> ReplayResult<Value> {
    match target {
        ActionTarget::Decoded(UseTarget::Index(found)) => Ok(hex(*found)),
        ActionTarget::Decoded(UseTarget::Name(found)) => Ok(json!(found)),
        ActionTarget::Text(_) => Err("an action target the loader did not decode".into()),
    }
}

/// A trigger's `uid`.
fn map_text(value: &Value) -> ReplayResult<MapText> {
    if is_undefined(value) {
        return Ok(MapText::Undefined);
    }
    Ok(MapText::Text(
        value.as_str().ok_or("expected text for uid")?.to_owned(),
    ))
}

/// A trigger's `uid` as recorded.
fn map_text_json(text: &MapText) -> ReplayResult<Value> {
    match text {
        MapText::Undefined => Ok(json!(["undefined"])),
        MapText::Text(found) => Ok(json!(found)),
        MapText::Method => Err("a uid that is a method".into()),
    }
}

/// One recorded trigger's record.
fn load_trigger_record(fields: &Map<String, Value>) -> ReplayResult<TriggerRecord> {
    let mut record = TriggerRecord::default();
    for (key, value) in fields {
        match key.as_str() {
            EXECUTE => record.execute = flag(value)?,
            "s_enabledd" => record.s_enabledd = flag(value)?,
            START_MAXCALLS => record.start_maxcalls = number(value)?,
            "actions_total" => record.actions_total = number(value)?,
            "actions_target_a" => record.actions_target_a = list(value, action_target)?,
            "actions_target_b" => record.actions_target_b = list(value, action_target)?,
            ACTION_TYPES => record.actions_type = list(value, number)?,
            "uid" => record.uid = map_text(value)?,
            _ => {}
        }
    }
    Ok(record)
}

/// Load the recorded triggers into both copies.
pub(crate) fn load_triggers(game: &mut Game, value: &Value) -> ReplayResult<()> {
    let recorded = value.as_array().ok_or("triggers")?;
    game.world.triggers.clear();
    game.level.triggers.clear();
    for element in recorded {
        if is_absent(element) {
            game.world.triggers.push(None);
            game.level.triggers.push(TriggerRecord::default());
            continue;
        }
        let fields = object(element)?;
        let mut trigger = Trigger {
            region_call_flag: fields.get(REGION_CALL_FLAG).map(flag).transpose()?,
            ..Trigger::default()
        };
        for (key, found) in fields {
            if let Some(slot) = trigger_slot(&mut trigger, key) {
                load_slot(slot, found).map_err(|error| format!("trigger {key}: {error}"))?;
            }
        }
        game.world.triggers.push(Some(trigger));
        game.level.triggers.push(load_trigger_record(fields)?);
    }
    Ok(())
}

/// The triggers after the call: each expected property read back from
/// the copy that holds it, any other as it was before.
pub(crate) fn dump_triggers(game: &mut Game, before: &Value, after: &Value) -> ReplayResult<Value> {
    let before = before.as_array().ok_or("triggers")?;
    let after = after.as_array().ok_or("triggers")?;
    let mut dumped = Vec::new();
    for (position, trigger) in game.world.triggers.iter_mut().enumerate() {
        let wanted = after.get(position).unwrap_or(&Value::Null);
        let previous = before.get(position);
        let (Some(trigger), Some(wanted_fields)) = (trigger.as_mut(), wanted.as_object()) else {
            dumped.push(previous.cloned().unwrap_or_else(|| wanted.clone()));
            continue;
        };
        let record = game.level.triggers.get(position).ok_or("trigger record")?;
        let previous_fields = previous.and_then(Value::as_object);
        let mut fields = Map::new();
        for key in wanted_fields.keys() {
            let earlier = previous_fields.and_then(|found| found.get(key));
            let value = match key.as_str() {
                EXECUTE => json!(record.execute),
                "s_enabledd" => json!(record.s_enabledd),
                START_MAXCALLS => hex(record.start_maxcalls),
                "actions_total" => hex(record.actions_total),
                "actions_target_a" => Value::Array(
                    record
                        .actions_target_a
                        .iter()
                        .map(action_target_json)
                        .collect::<ReplayResult<_>>()?,
                ),
                "actions_target_b" => Value::Array(
                    record
                        .actions_target_b
                        .iter()
                        .map(action_target_json)
                        .collect::<ReplayResult<_>>()?,
                ),
                ACTION_TYPES => {
                    Value::Array(record.actions_type.iter().copied().map(hex).collect())
                }
                "uid" => map_text_json(&record.uid)?,
                REGION_CALL_FLAG => trigger
                    .region_call_flag
                    .map_or(Value::Null, |found| json!(found)),
                _ => match trigger_slot(trigger, key) {
                    Some(slot) => dump_slot_over(slot, earlier, wanted_fields.get(key)),
                    None => earlier.cloned().unwrap_or(Value::Null),
                },
            };
            fields.insert(key.clone(), value);
        }
        dumped.push(Value::Object(fields));
    }
    Ok(Value::Array(dumped))
}

/// Load the recorded timers into both copies.
pub(crate) fn load_timers(game: &mut Game, value: &Value) -> ReplayResult<()> {
    let recorded = value.as_array().ok_or("timers")?;
    game.world.timers.clear();
    game.level.timers.clear();
    for element in recorded {
        if is_absent(element) {
            game.world.timers.push(None);
            game.level.timers.push(None);
            continue;
        }
        let mut timer = Timer::default();
        let mut record = TimerRecord {
            s_enabledd: false,
            start_maxcalls: 0.0,
            start_delay: 0.0,
        };
        for (key, found) in object(element)? {
            if let Some(slot) = timer_slot(&mut timer, key) {
                load_slot(slot, found).map_err(|error| format!("timer {key}: {error}"))?;
            }
            if let Some(slot) = timer_record_slot(&mut record, key) {
                load_slot(slot, found).map_err(|error| format!("timer {key}: {error}"))?;
            }
        }
        game.world.timers.push(Some(timer));
        game.level.timers.push(Some(record));
    }
    Ok(())
}

/// One property of a timer after the call: from the running values,
/// else from the starting values, else as it was before.
fn timer_value(
    timer: &mut Timer,
    record: &mut TimerRecord,
    key: &str,
    earlier: Option<&Value>,
    later: Option<&Value>,
) -> Value {
    if let Some(slot) = timer_slot(timer, key) {
        return dump_slot_over(slot, earlier, later);
    }
    if let Some(slot) = timer_record_slot(record, key) {
        return dump_slot_over(slot, earlier, later);
    }
    earlier.cloned().unwrap_or(Value::Null)
}

/// The timers after the call.
pub(crate) fn dump_timers(game: &mut Game, before: &Value, after: &Value) -> ReplayResult<Value> {
    let before = before.as_array().ok_or("timers")?;
    let after = after.as_array().ok_or("timers")?;
    let mut dumped = Vec::new();
    for (position, timer) in game.world.timers.iter_mut().enumerate() {
        let wanted = after.get(position).unwrap_or(&Value::Null);
        let previous = before.get(position);
        let record = game.level.timers.get_mut(position).and_then(Option::as_mut);
        let (Some(timer), Some(record), Some(wanted_fields)) =
            (timer.as_mut(), record, wanted.as_object())
        else {
            dumped.push(previous.cloned().unwrap_or_else(|| wanted.clone()));
            continue;
        };
        let previous_fields = previous.and_then(Value::as_object);
        let mut fields = Map::new();
        for key in wanted_fields.keys() {
            let earlier = previous_fields.and_then(|found| found.get(key));
            let later = wanted_fields.get(key);
            fields.insert(key.clone(), timer_value(timer, record, key, earlier, later));
        }
        dumped.push(Value::Object(fields));
    }
    Ok(Value::Array(dumped))
}
