//! Actions on the level's variables `level_variables`: set, copy
//! and compute a variable, and compare variables to skip the next
//! action or the rest of the trigger.
//!
//! A variable is a property of a plain object, named by the text of a
//! target (`""+v`); [`crate::level_variables::read_variable`] reads an
//! own property or `undefined`, and stops on a name the object inherits
//! from `Object.prototype`, whose value no variable models.
use crate::level_variables::{VariableValue, read_variable, write_variable};
use crate::map_load::first_pass::skin_properties::SkinValue;
use crate::region::UseTarget;
use crate::site::Site;
use crate::trigger::target::{Side, TargetValue, parse_integer, read};
use crate::trigger::{Action, Game, Runner, Stop};
use alloc::string::String;
use pb2_js_number::{js_floor, js_round};

/// The position a jump to another trigger leaves, which the runner's
/// `action_index++` makes its first action.
const GO_TO_START: f64 = -1.0;

/// The property name a target gives, `ToPropertyKey(v)`: its text. A
/// method, whose source text is not kept, stops at `line`.
pub(crate) fn name_of(target: &TargetValue, line: Site) -> Result<String, Stop> {
    target.to_text().ok_or(Stop::Untranslated(line))
}

/// A target as the value a variable takes. A method stops at `line`.
fn value_of(target: &TargetValue, line: Site) -> Result<VariableValue, Stop> {
    match target {
        TargetValue::Undefined => Ok(VariableValue::Undefined),
        TargetValue::Number(number) => Ok(VariableValue::Number(*number)),
        TargetValue::Text(text) => Ok(VariableValue::Text(text.clone())),
        TargetValue::Method => Err(Stop::Untranslated(line)),
    }
}

/// `level_variables[name]` ([`read_variable`]), stopping at `line` where
/// the lookup goes through a prototype a store of `__proto__` gave the
/// variables and is not modeled.
pub(crate) fn variable(game: &Game, name: &str, line: Site) -> Result<VariableValue, Stop> {
    read_variable(&game.state.level_variables, name).ok_or(Stop::Untranslated(line))
}

/// `level_variables[v]` for the target `v` on `side` of the action.
pub(crate) fn variable_at(
    game: &Game,
    action: Action,
    side: Side,
    line: Site,
) -> Result<VariableValue, Stop> {
    let target = read(game.level, action, side, line)?;
    let name = name_of(&target, line)?;
    variable(game, &name, line)
}

/// `level_variables[v]` for a value `v` the runner read before the
/// `switch` (`target_a` or `target_b`).
pub(crate) fn variable_of(
    game: &Game,
    target: &TargetValue,
    line: Site,
) -> Result<VariableValue, Stop> {
    let name = name_of(target, line)?;
    variable(game, &name, line)
}

/// `level_variables[A]=value`, A the action's first target.
pub(crate) fn set_first(
    game: &mut Game,
    action: Action,
    value: VariableValue,
    line: Site,
) -> Result<(), Stop> {
    let target = read(game.level, action, Side::First, line)?;
    let name = name_of(&target, line)?;
    write_variable(game.state, line, name, value);
    Ok(())
}

/// `action_index=triggers[a].actions_total`: the rest of the
/// trigger is skipped (cases 110 to 117 and 254).
pub(crate) fn skip_rest(
    game: &Game,
    action: Action,
    runner: &mut Runner,
    line: Site,
) -> Result<(), Stop> {
    runner.position = game
        .level
        .triggers
        .get(action.trigger)
        .ok_or(Stop::Thrown(line))?
        .actions_total;
    Ok(())
}

/// Case 100: variable A takes B.
pub(crate) fn set_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = read(game.level, action, Side::Second, Site::SetVariable)?;
    let value = value_of(&second, Site::SetVariable)?;
    set_first(game, action, value, Site::SetVariable)
}

/// Case 101: variable A takes B where it is `undefined`.
pub(crate) fn set_variable_once(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, Site::SetVariableOnce1)?;
    if current == VariableValue::Undefined {
        let second = read(game.level, action, Side::Second, Site::SetVariableOnce2)?;
        let value = value_of(&second, Site::SetVariableOnce2)?;
        set_first(game, action, value, Site::SetVariableOnce2)?;
    }
    Ok(())
}

/// Case 102: variable A becomes `parseFloat(A)+parseFloat(B)`.
pub(crate) fn add_number(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, Site::AddNumber)?;
    let second = read(game.level, action, Side::Second, Site::AddNumber)?;
    let sum = current.parse_float(&game.state.level_variables.arrays) + second.parse_float();
    set_first(game, action, VariableValue::Number(sum), Site::AddNumber)
}

/// Case 103: variable A is multiplied by `parseFloat(B)`.
pub(crate) fn multiply_number(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, Site::MultiplyNumber)?;
    let second = read(game.level, action, Side::Second, Site::MultiplyNumber)?;
    let product = current.to_number(&game.state.level_variables.arrays) * second.parse_float();
    set_first(
        game,
        action,
        VariableValue::Number(product),
        Site::MultiplyNumber,
    )
}

/// Case 104: variable A `+=` `parseFloat` of variable B: a text A takes
/// the number's text at its end.
pub(crate) fn add_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, Site::AddVariable)?;
    let added = variable_at(game, action, Side::Second, Site::AddVariable)?
        .parse_float(&game.state.level_variables.arrays);
    let sum = current.plus_number(added, &game.state.level_variables.arrays);
    set_first(game, action, sum, Site::AddVariable)
}

/// Case 105: variable A is multiplied by `parseFloat` of variable B.
pub(crate) fn multiply_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, Site::MultiplyVariable)?;
    let factor = variable_at(game, action, Side::Second, Site::MultiplyVariable)?
        .parse_float(&game.state.level_variables.arrays);
    let product = current.to_number(&game.state.level_variables.arrays) * factor;
    set_first(
        game,
        action,
        VariableValue::Number(product),
        Site::MultiplyVariable,
    )
}

/// Case 106: variable A takes `Math.random()*parseFloat(B)`.
pub(crate) fn set_random(game: &mut Game, action: Action) -> Result<(), Stop> {
    let draw = game
        .state
        .random()
        .ok_or(Stop::Untranslated(Site::SetRandom))?;
    let second = read(game.level, action, Side::Second, Site::SetRandom)?;
    let value = draw * second.parse_float();
    set_first(game, action, VariableValue::Number(value), Site::SetRandom)
}

/// Case 107: variable A takes `Math.floor(Math.random()*parseFloat(B))`.
pub(crate) fn set_random_integer(game: &mut Game, action: Action) -> Result<(), Stop> {
    let draw = game
        .state
        .random()
        .ok_or(Stop::Untranslated(Site::SetRandomInteger))?;
    let second = read(game.level, action, Side::Second, Site::SetRandomInteger)?;
    let value = js_floor(draw * second.parse_float());
    set_first(
        game,
        action,
        VariableValue::Number(value),
        Site::SetRandomInteger,
    )
}

/// Case 108: variable A is rounded, `Math.round`.
pub(crate) fn round_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, Site::RoundVariable)?;
    let value = js_round(current.to_number(&game.state.level_variables.arrays));
    set_first(
        game,
        action,
        VariableValue::Number(value),
        Site::RoundVariable,
    )
}

/// Case 109: variable A is rounded down, `Math.floor`.
pub(crate) fn floor_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, Site::FloorVariable)?;
    let value = js_floor(current.to_number(&game.state.level_variables.arrays));
    set_first(
        game,
        action,
        VariableValue::Number(value),
        Site::FloorVariable,
    )
}

/// Case 110: the rest of the trigger runs where variable A is greater
/// than variable B, both through `parseFloat`.
pub(crate) fn continue_if_greater(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, Site::ContinueIfGreater1)?
        .parse_float(&game.state.level_variables.arrays);
    let second = variable_at(game, action, Side::Second, Site::ContinueIfGreater1)?
        .parse_float(&game.state.level_variables.arrays);
    if first > second {
    } else {
        skip_rest(game, action, runner, Site::ContinueIfGreater2)?;
    }
    Ok(())
}

/// Case 111: the rest of the trigger runs where variable A is less than
/// variable B, both through `parseFloat`.
pub(crate) fn continue_if_less(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, Site::ContinueIfLess1)?
        .parse_float(&game.state.level_variables.arrays);
    let second = variable_at(game, action, Side::Second, Site::ContinueIfLess1)?
        .parse_float(&game.state.level_variables.arrays);
    if first < second {
    } else {
        skip_rest(game, action, runner, Site::ContinueIfLess2)?;
    }
    Ok(())
}

/// Case 112: the rest of the trigger runs where variable A is strictly
/// equal to variable B.
pub(crate) fn continue_if_equal(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, Site::ContinueIfEqual1)?;
    let second = variable_at(game, action, Side::Second, Site::ContinueIfEqual1)?;
    if first.strictly_equals(&second) {
    } else {
        skip_rest(game, action, runner, Site::ContinueIfEqual2)?;
    }
    Ok(())
}

/// Case 113: the rest of the trigger runs where variable A is not
/// strictly equal to variable B.
#[expect(clippy::if_not_else, reason = "Keep the original test")]
pub(crate) fn continue_if_not_equal(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, Site::ContinueIfNotEqual1)?;
    let second = variable_at(game, action, Side::Second, Site::ContinueIfNotEqual1)?;
    if !first.strictly_equals(&second) {
    } else {
        skip_rest(game, action, runner, Site::ContinueIfNotEqual2)?;
    }
    Ok(())
}

/// Case 114: the rest of the trigger runs where variable A is greater
/// than B, both through `parseFloat`.
pub(crate) fn continue_if_greater_than_value(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, Site::ContinueIfGreaterThanValue1)?
        .parse_float(&game.state.level_variables.arrays);
    let second = read(
        game.level,
        action,
        Side::Second,
        Site::ContinueIfGreaterThanValue1,
    )?
    .parse_float();
    if first > second {
    } else {
        skip_rest(game, action, runner, Site::ContinueIfGreaterThanValue2)?;
    }
    Ok(())
}

/// Case 115: the rest of the trigger runs where variable A is less than
/// B, both through `parseFloat`.
pub(crate) fn continue_if_less_than_value(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, Site::ContinueIfLessThanValue1)?
        .parse_float(&game.state.level_variables.arrays);
    let second = read(
        game.level,
        action,
        Side::Second,
        Site::ContinueIfLessThanValue1,
    )?
    .parse_float();
    if first < second {
    } else {
        skip_rest(game, action, runner, Site::ContinueIfLessThanValue2)?;
    }
    Ok(())
}

/// Case 116: the rest of the trigger runs where variable A is strictly
/// equal to B: a number variable never equals a text target.
pub(crate) fn continue_if_equal_to_value(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, Site::ContinueIfEqualToValue1)?;
    let target = read(
        game.level,
        action,
        Side::Second,
        Site::ContinueIfEqualToValue1,
    )?;
    let second = value_of(&target, Site::ContinueIfEqualToValue1)?;
    if first.strictly_equals(&second) {
    } else {
        skip_rest(game, action, runner, Site::ContinueIfEqualToValue2)?;
    }
    Ok(())
}

/// Case 117: the rest of the trigger runs where variable A is not
/// strictly equal to B.
#[expect(clippy::if_not_else, reason = "Keep the original test")]
pub(crate) fn continue_if_not_equal_to_value(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, Site::ContinueIfNotEqualToValue1)?;
    let target = read(
        game.level,
        action,
        Side::Second,
        Site::ContinueIfNotEqualToValue1,
    )?;
    let second = value_of(&target, Site::ContinueIfNotEqualToValue1)?;
    if !first.strictly_equals(&second) {
    } else {
        skip_rest(game, action, runner, Site::ContinueIfNotEqualToValue2)?;
    }
    Ok(())
}

/// Case 123: the next action is skipped unless the text of variable A,
/// `""+v`, equals the text of B.
pub(crate) fn skip_unless_text_equals(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, Site::SkipUnlessTextEquals)?
        .to_text(&game.state.level_variables.arrays);
    let target = read(game.level, action, Side::Second, Site::SkipUnlessTextEquals)?;
    let second = target
        .to_text()
        .ok_or(Stop::Untranslated(Site::SkipUnlessTextEquals))?;
    if first == second {
    } else {
        runner.position += 1.0;
    }
    Ok(())
}

/// Case 124: variable A becomes `parseFloat(A)%parseFloat(B)`.
pub(crate) fn remainder_number(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, Site::RemainderNumber)?;
    let second = read(game.level, action, Side::Second, Site::RemainderNumber)?;
    let remainder = current.parse_float(&game.state.level_variables.arrays) % second.parse_float();
    set_first(
        game,
        action,
        VariableValue::Number(remainder),
        Site::RemainderNumber,
    )
}

/// Case 127: variable A becomes `parseFloat` of itself modulo `parseFloat`
/// of variable B.
pub(crate) fn remainder_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, Site::RemainderVariable)?;
    let divisor = variable_at(game, action, Side::Second, Site::RemainderVariable)?;
    let arrays = &game.state.level_variables.arrays;
    let remainder = current.parse_float(arrays) % divisor.parse_float(arrays);
    set_first(
        game,
        action,
        VariableValue::Number(remainder),
        Site::RemainderVariable,
    )
}

/// Cases 295 and 326: variable A becomes the text B with each level
/// variable's value written in place of its name
/// (`replace_with_variables`, which reads a number as its text). A method,
/// which no map gives a target ([`TargetValue::Method`]), stops at the
/// line.
pub(crate) fn set_replaced_text(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let line = if case == REPLACED_TEXT {
        Site::SetReplacedText1
    } else {
        Site::SetReplacedText2
    };
    let text = read(game.level, action, Side::Second, line)?
        .to_text()
        .ok_or(Stop::Untranslated(line))?;
    let replaced =
        crate::level_variables::replace_with_variables(&game.state.level_variables, &text);
    set_first(game, action, VariableValue::Text(replaced), line)
}

/// The first of the two cases with the body of case 295; 326 is the
/// other.
const REPLACED_TEXT: u32 = 295;

/// Case 125: variable A takes the value of variable B.
pub(crate) fn copy_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = variable_at(game, action, Side::Second, Site::CopyVariable)?;
    set_first(game, action, value, Site::CopyVariable)
}

/// Case 361: the next action is skipped where the texts of variables A
/// and B, `String(v)`, are equal. A and B are the values the runner read
/// before the `switch`.
pub(crate) fn skip_if_texts_equal(
    game: &mut Game,
    runner: &mut Runner,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let first = variable_of(game, &targets.0, Site::SkipIfTextsEqual)?
        .to_text(&game.state.level_variables.arrays);
    let second = variable_of(game, &targets.1, Site::SkipIfTextsEqual)?
        .to_text(&game.state.level_variables.arrays);
    if first == second {
        runner.position += 1.0;
    }
    Ok(())
}

/// Case 362: the runner goes on with the trigger variable A names, from
/// its first action, in place of this one: `a=Math.floor(v)`,
/// `action_index=-1`.
pub(crate) fn go_to_trigger_in_variable(
    game: &mut Game,
    runner: &mut Runner,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let value = variable_of(game, &targets.0, Site::GoToTriggerInVariable)?;
    runner.trigger = UseTarget::Index(js_floor(
        value.to_number(&game.state.level_variables.arrays),
    ));
    runner.position = GO_TO_START;
    Ok(())
}

/// Case 363: the runner goes on with trigger A, from its first action,
/// in place of this one.
pub(crate) fn go_to_trigger(runner: &mut Runner, targets: &(TargetValue, TargetValue)) {
    runner.trigger = UseTarget::Index(js_floor(targets.0.to_number()));
    runner.position = GO_TO_START;
}

/// Case 364: the next action is skipped where variable A is greater than
/// variable B, both through the runner's `Number`, which is `parseFloat`.
pub(crate) fn skip_if_greater(
    game: &mut Game,
    runner: &mut Runner,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let first = variable_of(game, &targets.0, Site::SkipIfGreater)?
        .parse_float(&game.state.level_variables.arrays);
    let second = variable_of(game, &targets.1, Site::SkipIfGreater)?
        .parse_float(&game.state.level_variables.arrays);
    if first > second {
        runner.position += 1.0;
    }
    Ok(())
}

/// Case 365: the next action is skipped where variable A is less than
/// variable B, both through the runner's `Number`, which is `parseFloat`.
pub(crate) fn skip_if_less(
    game: &mut Game,
    runner: &mut Runner,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let first = variable_of(game, &targets.0, Site::SkipIfLess)?
        .parse_float(&game.state.level_variables.arrays);
    let second = variable_of(game, &targets.1, Site::SkipIfLess)?
        .parse_float(&game.state.level_variables.arrays);
    if first < second {
        runner.position += 1.0;
    }
    Ok(())
}

/// Case 131: variable A is divided by `parseFloat(B)`.
pub(crate) fn divide_number(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, Site::DivideNumber)?;
    let second = read(game.level, action, Side::Second, Site::DivideNumber)?;
    let quotient = current.to_number(&game.state.level_variables.arrays) / second.parse_float();
    set_first(
        game,
        action,
        VariableValue::Number(quotient),
        Site::DivideNumber,
    )
}

/// Case 132: variable A is divided by `parseFloat` of variable B.
pub(crate) fn divide_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, Site::DivideVariable)?;
    let divisor = variable_at(game, action, Side::Second, Site::DivideVariable)?
        .parse_float(&game.state.level_variables.arrays);
    let quotient = current.to_number(&game.state.level_variables.arrays) / divisor;
    set_first(
        game,
        action,
        VariableValue::Number(quotient),
        Site::DivideVariable,
    )
}

/// Case 137: variable A takes `mp_myid`, the local character's slot.
pub(crate) fn set_my_id(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = VariableValue::Number(game.state.mp_myid);
    set_first(game, action, value, Site::SetMyId)
}

/// Case 139: variable A takes 1 where the local player only watches the
/// match (`MP_spectator`), else 0.
pub(crate) fn set_spectating(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = if game.state.mp_spectator {
        1.0
    } else {
        0.0
    };
    set_first(
        game,
        action,
        VariableValue::Number(value),
        Site::SetSpectating,
    )
}

/// Case 154: variable A changes its sign, `-v`.
pub(crate) fn negate_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, Site::NegateVariable)?;
    let value = VariableValue::Number(-current.to_number(&game.state.level_variables.arrays));
    set_first(game, action, value, Site::NegateVariable)
}

/// Case 155: variable A takes `gspeed`, the game speed of this tick.
pub(crate) fn set_game_speed(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = VariableValue::Number(game.state.gspeed);
    set_first(game, action, value, Site::SetGameSpeed)
}

/// Case 180: variable A takes `trigger_player_initiator`.
pub(crate) fn set_initiator(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = VariableValue::Number(game.state.trigger_player_initiator);
    set_first(game, action, value, Site::SetInitiator)
}

/// Case 181: variable A takes `trigger_player_killer`.
pub(crate) fn set_killer(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = VariableValue::Number(game.state.trigger_player_killer);
    set_first(game, action, value, Site::SetKiller)
}

/// Cases 146 and 147: variable A takes the login `login_name` (146) or
/// the name `nick` (147) of the character that started the trigger,
/// `trigger_player_initiator`, in play or not; with no starter (-1)
/// `mens[-1]` is `undefined` and reading it throws.
pub(crate) fn set_initiator_name(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let line = if case == INITIATOR_LOGIN_CASE {
        Site::SetInitiatorName1
    } else {
        Site::SetInitiatorName2
    };
    let at = crate::atom::slot(game.state.trigger_player_initiator)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(line))?;
    let record = game
        .level
        .characters
        .get(at)
        .ok_or(Stop::Untranslated(line))?;
    let text = if case == INITIATOR_LOGIN_CASE {
        record.login_name.clone()
    } else {
        record.nickname.clone()
    };
    set_first(game, action, VariableValue::Text(text), line)
}

/// The case that stores the starter's login; 147 stores its name.
const INITIATOR_LOGIN_CASE: u32 = 146;

/// Case 337: variable A takes the side `side` (-1 or 1, where the
/// character faces) of character `Math.floor(B)`; A and B are the values
/// the runner read before the `switch`. A character that does not exist
/// throws.
pub(crate) fn set_side_of(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = pb2_js_number::js_floor(second.to_number());
    let side = crate::atom::slot(index)
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(Site::SetSideOf))?
        .side;
    let name = name_of(first, Site::SetSideOf)?;
    write_variable(
        game.state,
        Site::SetSideOf,
        name,
        VariableValue::Number(side),
    );
    Ok(())
}

/// Case 177: variable A takes the multiplayer game mode, `MP_type`
/// (`game_mode`), in a match and 0 elsewhere.
pub(crate) fn set_game_mode(game: &mut Game, action: Action) -> Result<(), Stop> {
    let mode = if game.state.mp_mode {
        game.state.game_mode
    } else {
        NO_GAME_MODE
    };
    set_first(game, action, VariableValue::Number(mode), Site::SetGameMode)
}

/// What case 177 stores outside a match.
const NO_GAME_MODE: f64 = 0.0;

/// Case 331: variable A takes the match settings
/// `GAMEPLAY_MODIFICATIONS`, the text the server or the campaign's mode
/// gives, `""` where it is declared.
pub(crate) fn set_match_settings(game: &mut Game, action: Action) -> Result<(), Stop> {
    let settings = game.state.main_timeline.load_input.match_settings.clone();
    set_first(
        game,
        action,
        VariableValue::Text(settings),
        Site::SetMatchSettings,
    )
}

/// A property of a character that cases 187 to 189 and 496 store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CharacterField {
    /// `login_name` (case 187).
    Login,
    /// `nick` (case 188).
    Name,
    /// `team` (case 189).
    Team,
    /// `act_movex`, the horizontal input (case 496).
    HorizontalInput,
    /// `act_movey`, the vertical input (case 497).
    VerticalInput,
    /// `!!act_fire ? 1 : 0`, the fire input as 1 or 0 (case 495).
    Firing,
}

/// `mens[key]` for a variable's value as a property key: a number that is
/// an index, or a value whose text is the canonical text of one; `None`
/// where the lookup reads `undefined`.
fn character_by_value(game: &Game, value: &VariableValue) -> Option<usize> {
    let at = match value {
        VariableValue::Number(number) => crate::atom::slot(*number),
        VariableValue::Undefined
        | VariableValue::Text(_)
        | VariableValue::Array(_)
        | VariableValue::Object(_)
        | VariableValue::Inherited(_) => {
            let text = value.to_text(&game.state.level_variables.arrays);
            let number = crate::script_value::string_to_number(&text);
            let is_canonical = crate::number_text::number_to_string(number) == text;
            crate::atom::slot(number).filter(|_| is_canonical)
        }
    }?;
    game.world.mens.get(at).map(|_| at)
}

/// The values case 495 stores for a character that fires and one that
/// does not.
const FIRING: f64 = 1.0;

/// See [`FIRING`].
const NOT_FIRING: f64 = 0.0;

/// Cases 187, 188, 189 and 495 to 497: variable A takes the login, the
/// name, the team, whether it fires, or the horizontal or vertical input
/// ([`CharacterField`]) of the character whose index variable B holds, in
/// play or not. A character that does not exist throws.
pub(crate) fn set_character_field(
    game: &mut Game,
    action: Action,
    field: CharacterField,
) -> Result<(), Stop> {
    let line = match field {
        CharacterField::Login => Site::SetCharacterField1,
        CharacterField::Name => Site::SetCharacterField2,
        CharacterField::Team => Site::SetCharacterField3,
        CharacterField::HorizontalInput => Site::SetCharacterField4,
        CharacterField::VerticalInput => Site::SetCharacterField5,
        CharacterField::Firing => Site::SetCharacterField6,
    };
    let key = variable_at(game, action, Side::Second, line)?;
    let at = character_by_value(game, &key).ok_or(Stop::Thrown(line))?;
    let character = game.world.mens.get(at).ok_or(Stop::Thrown(line))?;
    let value = match field {
        CharacterField::Team => VariableValue::Number(character.team),
        CharacterField::HorizontalInput => VariableValue::Number(character.act_movex),
        CharacterField::VerticalInput => VariableValue::Number(character.act_movey),
        CharacterField::Firing => {
            let firing = if character.act_fire {
                FIRING
            } else {
                NOT_FIRING
            };
            VariableValue::Number(firing)
        }
        CharacterField::Login | CharacterField::Name => {
            let record = game
                .level
                .characters
                .get(at)
                .ok_or(Stop::Untranslated(line))?;
            let text = match field {
                CharacterField::Login => record.login_name.clone(),
                CharacterField::Name
                | CharacterField::Team
                | CharacterField::HorizontalInput
                | CharacterField::VerticalInput
                | CharacterField::Firing => record.nickname.clone(),
            };
            VariableValue::Text(text)
        }
    };
    set_first(game, action, value, line)
}

/// Case 376: variable A takes character B's `stability`. A and B are the
/// values the runner read before the `switch`, B not converted; a
/// character that does not exist throws.
pub(crate) fn set_stability_of(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let stability = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(Site::SetStabilityOf))?
        .stability;
    let name = name_of(first, Site::SetStabilityOf)?;
    write_variable(
        game.state,
        Site::SetStabilityOf,
        name,
        VariableValue::Number(stability),
    );
    Ok(())
}

/// Case 148: variable A takes the match's room name `MP_room_name`, `""`
/// outside a match.
pub(crate) fn set_room_name(game: &mut Game, action: Action) -> Result<(), Stop> {
    let name = game.state.mp_room_name.clone();
    set_first(game, action, VariableValue::Text(name), Site::SetRoomName)
}

/// Cases 159 and 160: variable A takes who said the line that ran the
/// chat trigger, `user_says_id` (159), or the line, `user_says_text`
/// (160), as they are.
pub(crate) fn set_user_says(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let (value, line) = if case == USER_SAYS_ID_CASE {
        (game.state.user_says_id.clone(), Site::SetUserSays1)
    } else {
        (game.state.user_says_text.clone(), Site::SetUserSays2)
    };
    set_first(game, action, value, line)
}

/// The case that stores who said the line; 160 stores the line.
const USER_SAYS_ID_CASE: u32 = 159;

/// Case 294: variable A takes the variable that variable B names.
pub(crate) fn copy_named_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let name = variable_at(game, action, Side::Second, Site::CopyNamedVariable)?
        .to_text(&game.state.level_variables.arrays);
    let value = variable(game, &name, Site::CopyNamedVariable)?;
    set_first(game, action, value, Site::CopyNamedVariable)
}

/// Case 342: the variable that variable A names takes variable B. A and
/// B are the values the runner read before the `switch`.
pub(crate) fn set_named_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let name = variable_of(game, &targets.0, Site::SetNamedVariable)?
        .to_text(&game.state.level_variables.arrays);
    let value = variable_of(game, &targets.1, Site::SetNamedVariable)?;
    write_variable(game.state, Site::SetNamedVariable, name, value);
    Ok(())
}

/// What cases 184 and 185 store for a character not in the match,
/// `no_character`.
const NO_CHARACTER: &str = "Empty";

/// Cases 184 and 185: variable A takes the login (184) or the name (185)
/// of character B, or `"Empty"` where it is not in the match. B is
/// converted and not written back.
pub(crate) fn set_character_name(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let line = if case == LOGIN_CASE {
        Site::SetCharacterName1
    } else {
        Site::SetCharacterName2
    };
    let second = read(game.level, action, Side::Second, line)?.parse_integer();
    let at = second.slot().ok_or(Stop::Thrown(line))?;
    let is_in_match = game.world.mens.get(at).ok_or(Stop::Thrown(line))?.io;
    let text = if is_in_match {
        let record = game
            .level
            .characters
            .get(at)
            .ok_or(Stop::Untranslated(line))?;
        character_text(record, case)
    } else {
        String::from(NO_CHARACTER)
    };
    set_first(game, action, VariableValue::Text(text), line)
}

/// `login_name` (case 184) or `nick` (case 185) of a character.
fn character_text(record: &crate::map_load::character::CharacterRecord, case: u32) -> String {
    if case == LOGIN_CASE {
        record.login_name.clone()
    } else {
        record.nickname.clone()
    }
}

/// The case that stores the login; 185 stores the name.
const LOGIN_CASE: u32 = 184;

/// `regions[v]`.
fn region_of<'world>(
    game: &'world mut Game,
    value: &TargetValue,
    line: Site,
) -> Result<&'world mut crate::region::Region, Stop> {
    value
        .slot()
        .and_then(|at| game.world.regions.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// Cases 118 and 119: variable A takes region B's left (118) or top
/// (119).
pub(crate) fn set_region_corner(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let lines = if case == REGION_LEFT_CASE {
        (Site::SetRegionCorner1, Site::SetRegionCorner2)
    } else {
        (Site::SetRegionCorner3, Site::SetRegionCorner4)
    };
    let second = parse_integer(game.level, action, Side::Second, lines.0)?;
    let found = region_of(game, &second, lines.1)?;
    let coordinate = if case == REGION_LEFT_CASE {
        found.position_horizontal
    } else {
        found.position_vertical
    };
    set_first(game, action, VariableValue::Number(coordinate), lines.1)
}

/// The case that reads a region's left; 119 reads its top.
const REGION_LEFT_CASE: u32 = 118;

/// Cases 120 and 121: region A's left (120) or top (121) becomes
/// `parseFloat` of variable B.
pub(crate) fn move_region_to_variable(
    game: &mut Game,
    action: Action,
    case: u32,
) -> Result<(), Stop> {
    let lines = if case == REGION_LEFT_SET_CASE {
        (Site::MoveRegionToVariable1, Site::MoveRegionToVariable2)
    } else {
        (Site::MoveRegionToVariable3, Site::MoveRegionToVariable4)
    };
    let first = parse_integer(game.level, action, Side::First, lines.0)?;
    let coordinate = variable_at(game, action, Side::Second, lines.1)?
        .parse_float(&game.state.level_variables.arrays);
    let found = region_of(game, &first, lines.1)?;
    if case == REGION_LEFT_SET_CASE {
        found.position_horizontal = coordinate;
    } else {
        found.position_vertical = coordinate;
    }
    Ok(())
}

/// The case that sets a region's left; 121 sets its top.
const REGION_LEFT_SET_CASE: u32 = 120;

/// Case 122: variable A takes character B's health.
pub(crate) fn set_health_of(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = parse_integer(game.level, action, Side::Second, Site::SetHealthOf1)?;
    let health = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(Site::SetHealthOf2))?
        .hea;
    set_first(
        game,
        action,
        VariableValue::Number(health),
        Site::SetHealthOf2,
    )
}

/// What `placeholder_players[user_says_id]||mens[user_says_id]` gives
/// cases 157 and 158.
enum Speaker {
    /// Neither holds one: `undefined`.
    Nobody,
    /// The stand-in player of this multiplayer slot, whose login and name
    /// are its own properties.
    StandIn(usize),
    /// A value that has no login or name: a number or an object every
    /// array inherits.
    Nameless,
    /// The character at this slot.
    Character(usize),
}

/// `placeholder_players[user_says_id]||mens[user_says_id]`, the id as a
/// key on both arrays ([`crate::trigger::array_keys`]): an index names a
/// stand-in or a character; `length` names a number, true where the
/// array is not empty, and a property every array inherits an object,
/// which have no login or name, like a stand-in; anything else names
/// nothing.
fn speaker(game: &Game) -> Speaker {
    use crate::trigger::array_keys::ArrayKey;
    let placeholders = &game.state.main_timeline.level_start.placeholder_players;
    let key = crate::trigger::array_keys::of_value(
        &game.state.user_says_id,
        &game.state.level_variables.arrays,
    );
    match key {
        ArrayKey::Index(at) => {
            if placeholders.get(at).is_some_and(Option::is_some) {
                return Speaker::StandIn(at);
            }
            if game.world.mens.get(at).is_some() {
                return Speaker::Character(at);
            }
            Speaker::Nobody
        }
        ArrayKey::Length if placeholders.is_empty() && game.world.mens.is_empty() => {
            Speaker::Nobody
        }
        ArrayKey::Length | ArrayKey::Inherited => Speaker::Nameless,
        ArrayKey::Missing => Speaker::Nobody,
    }
}

/// What case 157 stores where nobody said the line,
/// `nobody_login`.
const NOBODY_LOGIN: &str = ".nobody";

/// What case 158 stores where nobody said the line,
/// `no_character`.
const NOBODY_NAME: &str = "Empty";

/// The case that stores the speaker's login; 158 stores its name.
const SPEAKER_LOGIN_CASE: u32 = 157;

/// Cases 157 and 158: variable A takes the login `login_name` (157) or
/// the name `nick` (158) of who said the line that ran the chat trigger,
/// `user_says_id`: the stand-in of its slot (its own `login` or
/// `nickname`, `undefined` where the server named none), or the character;
/// with neither, `.nobody` (157) or `Empty` (158). `player` is a `let`
/// local of the case.
///
/// # Incomplete
/// A stand-in's login or name of another type than a number or a text
/// (the server's first state can give any) stops.
pub(crate) fn set_speaker_name(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let is_login = case == SPEAKER_LOGIN_CASE;
    let line = if is_login {
        Site::SetSpeakerName1
    } else {
        Site::SetSpeakerName2
    };
    let value = match speaker(game) {
        Speaker::Nobody => {
            let text = if is_login {
                NOBODY_LOGIN
            } else {
                NOBODY_NAME
            };
            VariableValue::Text(String::from(text))
        }
        Speaker::Nameless => VariableValue::Undefined,
        Speaker::StandIn(at) => {
            let key = if is_login {
                crate::placeholder_player::LOGIN_KEY
            } else {
                crate::placeholder_player::NICKNAME_KEY
            };
            let held = game
                .state
                .main_timeline
                .level_start
                .placeholder_players
                .get(at)
                .and_then(Option::as_ref)
                .and_then(|stand_in| stand_in.get(key))
                .ok_or(Stop::Untranslated(line))?;
            match held {
                SkinValue::Undefined => VariableValue::Undefined,
                SkinValue::Number(number) => VariableValue::Number(number),
                SkinValue::Text(text) => VariableValue::Text(text),
                SkinValue::Null
                | SkinValue::Boolean(_)
                | SkinValue::Array(_)
                | SkinValue::Object(_) => return Err(Stop::Untranslated(line)),
            }
        }
        Speaker::Character(at) => {
            let record = game
                .level
                .characters
                .get(at)
                .ok_or(Stop::Untranslated(line))?;
            let text = if is_login {
                record.login_name.clone()
            } else {
                record.nickname.clone()
            };
            VariableValue::Text(text)
        }
    };
    set_first(game, action, value, line)
}
