//! Actions on a character's or vehicle's chat name and label, a
//! character's trigger flag, a vehicle's visibility and destroyed
//! trigger, and the start of a region's trigger with a given starter.
use crate::contact::Event;
use crate::level_variables::{ScriptArray, VariableValue, is_inherited_name};
use crate::region::UseTarget;
use crate::script_value::string_to_number;
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::TargetValue;
use crate::trigger::variables::variable_of;
use crate::trigger::{Game, Runner, Stop};

/// The text the flag actions compare with.
const TRUE_TEXT: &str = "true";

/// The own property every array has besides its elements.
const LENGTH_NAME: &str = "length";

/// Where a trigger flag action reads its value.
#[derive(Debug, Clone, Copy)]
pub(crate) enum FlagSource {
    /// `level_variables[target_b]` (cases 502 and 504).
    Variable,
    /// `target_b` itself (case 503).
    Target,
}

/// Which object a chat name action names.
#[derive(Debug, Clone, Copy)]
pub(crate) enum NameOwner {
    /// `mens` (case 455).
    Character,
    /// `vehicles` (case 476).
    Vehicle,
}

/// Where a region start action reads its starter.
#[derive(Debug, Clone, Copy)]
pub(crate) enum StarterSource {
    /// `target_b` (case 440).
    Target,
    /// `level_variables[target_b]` (case 499).
    Variable,
}

/// `value=="true"`: a number compares with the text's number (NaN), an
/// array or a plain object as its text.
#[expect(clippy::float_cmp, reason = "The original compares loosely")]
fn loosely_equals_true(value: &VariableValue, arrays: &[ScriptArray]) -> bool {
    match value {
        VariableValue::Undefined => false,
        VariableValue::Number(number) => *number == string_to_number(TRUE_TEXT),
        VariableValue::Text(text) => text == TRUE_TEXT,
        VariableValue::Array(_) | VariableValue::Object(_) | VariableValue::Inherited(_) => {
            value.to_text(arrays) == TRUE_TEXT
        }
    }
}

/// `to_int(v)`, `Math.floor` of `v` as a number, as an array slot.
fn floored_slot(number: f64) -> Option<usize> {
    crate::atom::slot(pb2_js_number::js_floor(number))
}

/// `level_variables[v]` as a number.
fn variable_number(game: &Game, target: &TargetValue, line: Site) -> Result<f64, Stop> {
    let value = variable_of(game, target, line)?;
    Ok(value.to_number(&game.state.level_variables.arrays))
}

/// Cases 502 to 504: character `to_int` of variable A gets the trigger
/// flag `trigger_flag`, whether variable B (502, 504) or B itself (503)
/// loosely equals the text `true`. A character that does not exist
/// throws where the flag is set, after the value is read.
pub(crate) fn set_trigger_flag(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    source: FlagSource,
    line: Site,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let at = floored_slot(variable_number(game, first, line)?);
    let flag = match source {
        FlagSource::Variable => {
            let value = variable_of(game, second, line)?;
            loosely_equals_true(&value, &game.state.level_variables.arrays)
        }
        FlagSource::Target => second.loosely_equals_text(TRUE_TEXT),
    };
    let record = at
        .filter(|at| game.world.mens.get(*at).is_some())
        .and_then(|at| game.level.characters.get_mut(at))
        .ok_or(Stop::Thrown(line))?;
    record.trigger_flag = Some(flag);
    Ok(())
}

/// Case 455 and 476: character (455) or vehicle (476) `to_int(A)` gets
/// variable B as its chat name `chat_name` and as the text of its label
/// `gui.txt1`, the value as it is ([`TriggerEvent::CharacterLabel`],
/// [`TriggerEvent::VehicleLabel`]). One that does not exist throws where
/// its `gui` is read.
pub(crate) fn set_chat_name(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    owner: NameOwner,
    line: Site,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = pb2_js_number::js_floor(first.to_number());
    let at = crate::atom::slot(index);
    let exists = match owner {
        NameOwner::Character => at.is_some_and(|at| game.world.mens.get(at).is_some()),
        NameOwner::Vehicle => at.is_some_and(|at| game.world.vehicles.get(at).is_some()),
    };
    let at = at.filter(|_| exists).ok_or(Stop::Thrown(line))?;
    let value = variable_of(game, second, line)?;
    match owner {
        NameOwner::Character => {
            game.events
                .push(Event::Trigger(TriggerEvent::CharacterLabel(
                    index,
                    value.clone(),
                )));
            game.level
                .characters
                .get_mut(at)
                .ok_or(Stop::Untranslated(line))?
                .chat_name = Some(value);
        }
        NameOwner::Vehicle => {
            game.events.push(Event::Trigger(TriggerEvent::VehicleLabel(
                index,
                value.clone(),
            )));
            game.level
                .vehicles
                .get_mut(at)
                .ok_or(Stop::Untranslated(line))?
                .chat_name = Some(value);
        }
    }
    Ok(())
}

/// Case 456: the label `gui.txt1` of character `to_int(A)` shows variable
/// B, the value as it is ([`TriggerEvent::CharacterLabel`]). A character
/// that does not exist throws where its `gui` is read.
pub(crate) fn set_label_text(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    line: Site,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = pb2_js_number::js_floor(first.to_number());
    crate::atom::slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(line))?;
    let value = variable_of(game, second, line)?;
    game.events
        .push(Event::Trigger(TriggerEvent::CharacterLabel(index, value)));
    Ok(())
}

/// Case 518: the runner's `target_a` becomes `to_int` of variable A and
/// `target_b` the text `String` of variable B; character `target_a` gets
/// that text as its chat name `chat_name`, then its label `gui.txt1`
/// shows the chat name ([`TriggerEvent::CharacterLabel`]). A character
/// that does not exist throws where the chat name is set.
pub(crate) fn set_chat_name_by_variables(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    lines: (Site, Site),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let (set_line, label_line) = lines;
    let index = pb2_js_number::js_floor(variable_number(game, first, set_line)?);
    let text = variable_of(game, second, set_line)?.to_text(&game.state.level_variables.arrays);
    let at = crate::atom::slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(set_line))?;
    let record = game
        .level
        .characters
        .get_mut(at)
        .ok_or(Stop::Untranslated(set_line))?;
    record.chat_name = Some(VariableValue::Text(text));
    let shown = record
        .chat_name
        .clone()
        .ok_or(Stop::Untranslated(label_line))?;
    game.events
        .push(Event::Trigger(TriggerEvent::CharacterLabel(index, shown)));
    Ok(())
}

/// Case 438: vehicle `to_int(A)` is shown in view, `shown`, where B is
/// strictly the text `true`. A vehicle that does not exist throws.
pub(crate) fn show_vehicle(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    line: Site,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let shown = matches!(second, TargetValue::Text(text) if text == TRUE_TEXT);
    floored_slot(first.to_number())
        .and_then(|at| game.world.vehicles.get_mut(at))
        .ok_or(Stop::Thrown(line))?
        .shown = shown;
    Ok(())
}

/// Case 439: vehicle `to_int(A)` keeps B, as it is, as the trigger to
/// call when it is destroyed, `destroyed_trigger`, which nothing reads.
/// A vehicle that does not exist throws.
pub(crate) fn set_destroyed_trigger(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    line: Site,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let value = match second {
        TargetValue::Undefined => VariableValue::Undefined,
        TargetValue::Number(number) => VariableValue::Number(*number),
        TargetValue::Text(text) => VariableValue::Text(text.clone()),
        TargetValue::Method => return Err(Stop::Untranslated(line)),
    };
    let at = floored_slot(first.to_number())
        .filter(|at| game.world.vehicles.get(*at).is_some())
        .ok_or(Stop::Thrown(line))?;
    game.level
        .vehicles
        .get_mut(at)
        .ok_or(Stop::Untranslated(line))?
        .destroyed_trigger = Some(value);
    Ok(())
}

/// Cases 440 and 499: `trigger_player_initiator` becomes `to_int` of B
/// (440) or of variable B (499); the trigger region A starts,
/// `regions[A].use_target`, gets `region_call_flag` false and is called
/// before this trigger's next action. A region that does not exist, or a
/// target that names no trigger, throws after the starter is set; a
/// target named by a property every array has is not translated.
pub(crate) fn start_region(
    game: &mut Game,
    runner: &mut Runner,
    targets: &(TargetValue, TargetValue),
    source: StarterSource,
    line: Site,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let starter = match source {
        StarterSource::Target => second.to_number(),
        StarterSource::Variable => variable_number(game, second, line)?,
    };
    game.state.trigger_player_initiator = pb2_js_number::js_floor(starter);
    let target = first
        .slot()
        .and_then(|at| game.world.regions.get(at))
        .ok_or(Stop::Thrown(line))?
        .use_target
        .clone();
    if let UseTarget::Name(name) = &target
        && (name == LENGTH_NAME || is_inherited_name(name))
    {
        return Err(Stop::Untranslated(line));
    }
    target
        .slot()
        .and_then(|at| game.world.triggers.get_mut(at))
        .and_then(Option::as_mut)
        .ok_or(Stop::Thrown(line))?
        .region_call_flag = Some(false);
    runner.push(target);
    Ok(())
}
