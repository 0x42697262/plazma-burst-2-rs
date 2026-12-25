//! Actions on the level's variables `level_variables` (`$ррAН`,
//! frame2.js:14880): set, copy and compute a variable, and compare
//! variables to skip the next action or the rest of the trigger.
//!
//! A variable is a property of a plain object, named by the text of a
//! target (`""+v`); [`crate::level_variables::read_variable`] reads an
//! own property or `undefined`, and stops on a name the object inherits
//! from `Object.prototype`, whose value no variable models.
use crate::level_variables::{VariableValue, read_variable, write_variable};
use crate::region::UseTarget;
use crate::trigger::target::{Side, TargetValue, parse_integer, read};
use crate::trigger::{Action, Game, Runner, Stop};
use alloc::string::String;
use pb2_js_number::{js_floor, js_round};

/// The position a jump to another trigger leaves, which the runner's
/// `$рМHо++` makes its first action.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:4459–4459
const GO_TO_START: f64 = -1.0;

/// The property name a target gives, `ToPropertyKey(v)`: its text. A
/// method, whose source text is not kept, stops at `line`.
pub(crate) fn name_of(target: &TargetValue, line: u32) -> Result<String, Stop> {
    target.to_text().ok_or(Stop::Untranslated(line))
}

/// A target as the value a variable takes. A method stops at `line`.
fn value_of(target: &TargetValue, line: u32) -> Result<VariableValue, Stop> {
    match target {
        TargetValue::Undefined => Ok(VariableValue::Undefined),
        TargetValue::Number(number) => Ok(VariableValue::Number(*number)),
        TargetValue::Text(text) => Ok(VariableValue::Text(text.clone())),
        TargetValue::Method => Err(Stop::Untranslated(line)),
    }
}

/// `level_variables[name]`, stopping at `line` on an inherited name.
pub(crate) fn variable(game: &Game, name: &str, line: u32) -> Result<VariableValue, Stop> {
    read_variable(&game.state.level_variables, name).ok_or(Stop::Untranslated(line))
}

/// `level_variables[v]` for the target `v` on `side` of the action.
pub(crate) fn variable_at(
    game: &Game,
    action: Action,
    side: Side,
    line: u32,
) -> Result<VariableValue, Stop> {
    let target = read(game.level, action, side, line)?;
    let name = name_of(&target, line)?;
    variable(game, &name, line)
}

/// `level_variables[v]` for a value `v` the runner read before the
/// `switch` (`$ОIo1o` or `$сp0pН`).
pub(crate) fn variable_of(
    game: &Game,
    target: &TargetValue,
    line: u32,
) -> Result<VariableValue, Stop> {
    let name = name_of(target, line)?;
    variable(game, &name, line)
}

/// `level_variables[A]=value`, A the action's first target.
pub(crate) fn set_first(
    game: &mut Game,
    action: Action,
    value: VariableValue,
    line: u32,
) -> Result<(), Stop> {
    let target = read(game.level, action, Side::First, line)?;
    let name = name_of(&target, line)?;
    write_variable(game.state, line, name, value);
    Ok(())
}

/// `$рМHо=triggers[a].actions_total`: the rest of the trigger is
/// skipped (cases 110 to 117 and 254).
pub(crate) fn skip_rest(
    game: &Game,
    action: Action,
    runner: &mut Runner,
    line: u32,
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
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2273–2276
pub(crate) fn set_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = read(game.level, action, Side::Second, 2274)?;
    let value = value_of(&second, 2274)?;
    set_first(game, action, value, 2274)
}

/// Case 101: variable A takes B where it is `undefined`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2277–2281
pub(crate) fn set_variable_once(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, 2278)?;
    if current == VariableValue::Undefined {
        let second = read(game.level, action, Side::Second, 2279)?;
        let value = value_of(&second, 2279)?;
        set_first(game, action, value, 2279)?;
    }
    Ok(())
}

/// Case 102: variable A becomes `parseFloat(A)+parseFloat(B)`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2282–2285
pub(crate) fn add_number(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, 2283)?;
    let second = read(game.level, action, Side::Second, 2283)?;
    let sum = current.parse_float(&game.state.level_variables.arrays) + second.parse_float();
    set_first(game, action, VariableValue::Number(sum), 2283)
}

/// Case 103: variable A is multiplied by `parseFloat(B)`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2286–2289
pub(crate) fn multiply_number(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, 2287)?;
    let second = read(game.level, action, Side::Second, 2287)?;
    let product = current.to_number(&game.state.level_variables.arrays) * second.parse_float();
    set_first(game, action, VariableValue::Number(product), 2287)
}

/// Case 104: variable A `+=` `parseFloat` of variable B: a text A takes
/// the number's text at its end.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2290–2293
pub(crate) fn add_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, 2291)?;
    let added = variable_at(game, action, Side::Second, 2291)?
        .parse_float(&game.state.level_variables.arrays);
    let sum = current.plus_number(added, &game.state.level_variables.arrays);
    set_first(game, action, sum, 2291)
}

/// Case 105: variable A is multiplied by `parseFloat` of variable B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2294–2297
pub(crate) fn multiply_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, 2295)?;
    let factor = variable_at(game, action, Side::Second, 2295)?
        .parse_float(&game.state.level_variables.arrays);
    let product = current.to_number(&game.state.level_variables.arrays) * factor;
    set_first(game, action, VariableValue::Number(product), 2295)
}

/// Case 106: variable A takes `Math.random()*parseFloat(B)`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2298–2301
pub(crate) fn set_random(game: &mut Game, action: Action) -> Result<(), Stop> {
    let draw = game.state.random().ok_or(Stop::Untranslated(2299))?;
    let second = read(game.level, action, Side::Second, 2299)?;
    let value = draw * second.parse_float();
    set_first(game, action, VariableValue::Number(value), 2299)
}

/// Case 107: variable A takes `Math.floor(Math.random()*parseFloat(B))`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2302–2305
pub(crate) fn set_random_integer(game: &mut Game, action: Action) -> Result<(), Stop> {
    let draw = game.state.random().ok_or(Stop::Untranslated(2303))?;
    let second = read(game.level, action, Side::Second, 2303)?;
    let value = js_floor(draw * second.parse_float());
    set_first(game, action, VariableValue::Number(value), 2303)
}

/// Case 108: variable A is rounded, `Math.round`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2306–2309
pub(crate) fn round_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, 2307)?;
    let value = js_round(current.to_number(&game.state.level_variables.arrays));
    set_first(game, action, VariableValue::Number(value), 2307)
}

/// Case 109: variable A is rounded down, `Math.floor`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2310–2313
pub(crate) fn floor_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, 2311)?;
    let value = js_floor(current.to_number(&game.state.level_variables.arrays));
    set_first(game, action, VariableValue::Number(value), 2311)
}

/// Case 110: the rest of the trigger runs where variable A is greater
/// than variable B, both through `parseFloat`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2314–2322
pub(crate) fn continue_if_greater(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, 2315)?
        .parse_float(&game.state.level_variables.arrays);
    let second = variable_at(game, action, Side::Second, 2315)?
        .parse_float(&game.state.level_variables.arrays);
    if first > second {
    } else {
        skip_rest(game, action, runner, 2320)?;
    }
    Ok(())
}

/// Case 111: the rest of the trigger runs where variable A is less than
/// variable B, both through `parseFloat`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2323–2331
pub(crate) fn continue_if_less(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, 2324)?
        .parse_float(&game.state.level_variables.arrays);
    let second = variable_at(game, action, Side::Second, 2324)?
        .parse_float(&game.state.level_variables.arrays);
    if first < second {
    } else {
        skip_rest(game, action, runner, 2329)?;
    }
    Ok(())
}

/// Case 112: the rest of the trigger runs where variable A is strictly
/// equal to variable B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2332–2340
pub(crate) fn continue_if_equal(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, 2333)?;
    let second = variable_at(game, action, Side::Second, 2333)?;
    if first.strictly_equals(&second) {
    } else {
        skip_rest(game, action, runner, 2338)?;
    }
    Ok(())
}

/// Case 113: the rest of the trigger runs where variable A is not
/// strictly equal to variable B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2341–2349
#[expect(clippy::if_not_else, reason = "Keep the original test")]
pub(crate) fn continue_if_not_equal(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, 2342)?;
    let second = variable_at(game, action, Side::Second, 2342)?;
    if !first.strictly_equals(&second) {
    } else {
        skip_rest(game, action, runner, 2347)?;
    }
    Ok(())
}

/// Case 114: the rest of the trigger runs where variable A is greater
/// than B, both through `parseFloat`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2350–2358
pub(crate) fn continue_if_greater_than_value(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, 2351)?
        .parse_float(&game.state.level_variables.arrays);
    let second = read(game.level, action, Side::Second, 2351)?.parse_float();
    if first > second {
    } else {
        skip_rest(game, action, runner, 2356)?;
    }
    Ok(())
}

/// Case 115: the rest of the trigger runs where variable A is less than
/// B, both through `parseFloat`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2359–2367
pub(crate) fn continue_if_less_than_value(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, 2360)?
        .parse_float(&game.state.level_variables.arrays);
    let second = read(game.level, action, Side::Second, 2360)?.parse_float();
    if first < second {
    } else {
        skip_rest(game, action, runner, 2365)?;
    }
    Ok(())
}

/// Case 116: the rest of the trigger runs where variable A is strictly
/// equal to B: a number variable never equals a text target.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2368–2376
pub(crate) fn continue_if_equal_to_value(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, 2369)?;
    let target = read(game.level, action, Side::Second, 2369)?;
    let second = value_of(&target, 2369)?;
    if first.strictly_equals(&second) {
    } else {
        skip_rest(game, action, runner, 2374)?;
    }
    Ok(())
}

/// Case 117: the rest of the trigger runs where variable A is not
/// strictly equal to B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2377–2385
#[expect(clippy::if_not_else, reason = "Keep the original test")]
pub(crate) fn continue_if_not_equal_to_value(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first = variable_at(game, action, Side::First, 2378)?;
    let target = read(game.level, action, Side::Second, 2378)?;
    let second = value_of(&target, 2378)?;
    if !first.strictly_equals(&second) {
    } else {
        skip_rest(game, action, runner, 2383)?;
    }
    Ok(())
}

/// Case 123: the next action is skipped unless the text of variable A,
/// `""+v`, equals the text of B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2411–2422
pub(crate) fn skip_unless_text_equals(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let first =
        variable_at(game, action, Side::First, 2415)?.to_text(&game.state.level_variables.arrays);
    let target = read(game.level, action, Side::Second, 2415)?;
    let second = target.to_text().ok_or(Stop::Untranslated(2415))?;
    if first == second {
    } else {
        runner.position += 1.0;
    }
    Ok(())
}

/// Case 124: variable A becomes `parseFloat(A)%parseFloat(B)`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2423–2426
pub(crate) fn remainder_number(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, 2424)?;
    let second = read(game.level, action, Side::Second, 2424)?;
    let remainder = current.parse_float(&game.state.level_variables.arrays) % second.parse_float();
    set_first(game, action, VariableValue::Number(remainder), 2424)
}

/// Case 127: variable A becomes `parseFloat` of itself modulo `parseFloat`
/// of variable B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2450–2452
pub(crate) fn remainder_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, 2451)?;
    let divisor = variable_at(game, action, Side::Second, 2451)?;
    let arrays = &game.state.level_variables.arrays;
    let remainder = current.parse_float(arrays) % divisor.parse_float(arrays);
    set_first(game, action, VariableValue::Number(remainder), 2451)
}

/// Cases 295 and 326: variable A becomes the text B with each level
/// variable's value written in place of its name
/// (`replace_with_variables`, which reads a number as its text). A method
/// stops at the line.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3859–3863 and 4171–4175
pub(crate) fn set_replaced_text(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let line = if case == REPLACED_TEXT {
        3861
    } else {
        4173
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
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:3859–3859
const REPLACED_TEXT: u32 = 295;

/// Case 125: variable A takes the value of variable B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2427–2430
pub(crate) fn copy_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = variable_at(game, action, Side::Second, 2428)?;
    set_first(game, action, value, 2428)
}

/// Case 361: the next action is skipped where the texts of variables A
/// and B, `String(v)`, are equal. A and B are the values the runner read
/// before the `switch`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4453–4456
pub(crate) fn skip_if_texts_equal(
    game: &mut Game,
    runner: &mut Runner,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let first = variable_of(game, &targets.0, 4454)?.to_text(&game.state.level_variables.arrays);
    let second = variable_of(game, &targets.1, 4454)?.to_text(&game.state.level_variables.arrays);
    if first == second {
        runner.position += 1.0;
    }
    Ok(())
}

/// Case 362: the runner goes on with the trigger variable A names, from
/// its first action, in place of this one: `a=Math.floor(v)`,
/// `$рМHо=-1`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4457–4460
pub(crate) fn go_to_trigger_in_variable(
    game: &mut Game,
    runner: &mut Runner,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let value = variable_of(game, &targets.0, 4458)?;
    runner.trigger = UseTarget::Index(js_floor(
        value.to_number(&game.state.level_variables.arrays),
    ));
    runner.position = GO_TO_START;
    Ok(())
}

/// Case 363: the runner goes on with trigger A, from its first action,
/// in place of this one.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4461–4464
pub(crate) fn go_to_trigger(runner: &mut Runner, targets: &(TargetValue, TargetValue)) {
    runner.trigger = UseTarget::Index(js_floor(targets.0.to_number()));
    runner.position = GO_TO_START;
}

/// Case 364: the next action is skipped where variable A is greater than
/// variable B, both through the runner's `Number`, which is `parseFloat`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4465–4468
pub(crate) fn skip_if_greater(
    game: &mut Game,
    runner: &mut Runner,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let first =
        variable_of(game, &targets.0, 4466)?.parse_float(&game.state.level_variables.arrays);
    let second =
        variable_of(game, &targets.1, 4466)?.parse_float(&game.state.level_variables.arrays);
    if first > second {
        runner.position += 1.0;
    }
    Ok(())
}

/// Case 365: the next action is skipped where variable A is less than
/// variable B, both through the runner's `Number`, which is `parseFloat`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4469–4472
pub(crate) fn skip_if_less(
    game: &mut Game,
    runner: &mut Runner,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let first =
        variable_of(game, &targets.0, 4470)?.parse_float(&game.state.level_variables.arrays);
    let second =
        variable_of(game, &targets.1, 4470)?.parse_float(&game.state.level_variables.arrays);
    if first < second {
        runner.position += 1.0;
    }
    Ok(())
}

/// Case 131: variable A is divided by `parseFloat(B)`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2481–2483
pub(crate) fn divide_number(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, 2482)?;
    let second = read(game.level, action, Side::Second, 2482)?;
    let quotient = current.to_number(&game.state.level_variables.arrays) / second.parse_float();
    set_first(game, action, VariableValue::Number(quotient), 2482)
}

/// Case 132: variable A is divided by `parseFloat` of variable B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2484–2486
pub(crate) fn divide_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, 2485)?;
    let divisor = variable_at(game, action, Side::Second, 2485)?
        .parse_float(&game.state.level_variables.arrays);
    let quotient = current.to_number(&game.state.level_variables.arrays) / divisor;
    set_first(game, action, VariableValue::Number(quotient), 2485)
}

/// Case 137: variable A takes `mp_myid`, the local character's slot.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2499–2501
pub(crate) fn set_my_id(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = VariableValue::Number(game.state.mp_myid);
    set_first(game, action, value, 2500)
}

/// Case 154: variable A changes its sign, `-v`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2604–2607
pub(crate) fn negate_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, 2606)?;
    let value = VariableValue::Number(-current.to_number(&game.state.level_variables.arrays));
    set_first(game, action, value, 2606)
}

/// Case 155: variable A takes `gspeed`, the game speed of this tick.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2609–2611
pub(crate) fn set_game_speed(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = VariableValue::Number(game.state.gspeed);
    set_first(game, action, value, 2610)
}

/// Case 180: variable A takes `trigger_player_initiator`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2886–2888
pub(crate) fn set_initiator(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = VariableValue::Number(game.state.trigger_player_initiator);
    set_first(game, action, value, 2887)
}

/// Case 181: variable A takes `trigger_player_killer`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2890–2892
pub(crate) fn set_killer(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = VariableValue::Number(game.state.trigger_player_killer);
    set_first(game, action, value, 2891)
}

/// Cases 146 and 147: variable A takes the login `login_name` (146) or
/// the name `nick` (147) of the character that started the trigger,
/// `trigger_player_initiator`, in play or not; with no starter (-1)
/// `mens[-1]` is `undefined` and reading it throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2561–2566
pub(crate) fn set_initiator_name(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let line = if case == INITIATOR_LOGIN_CASE {
        2562
    } else {
        2565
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
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:2561–2561
const INITIATOR_LOGIN_CASE: u32 = 146;

/// Case 337: variable A takes the side `side` (-1 or 1, where the
/// character faces) of character `Math.floor(B)`; A and B are the values
/// the runner read before the `switch`. A character that does not exist
/// throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4265–4274
pub(crate) fn set_side_of(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = pb2_js_number::js_floor(second.to_number());
    let side = crate::atom::slot(index)
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(4272))?
        .side;
    let name = name_of(first, 4272)?;
    write_variable(game.state, 4272, name, VariableValue::Number(side));
    Ok(())
}

/// Case 177: variable A takes the multiplayer game mode, `MP_type`
/// (`game_mode`), in a match and 0 elsewhere.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2836–2838
pub(crate) fn set_game_mode(game: &mut Game, action: Action) -> Result<(), Stop> {
    let mode = if game.state.mp_mode {
        game.state.game_mode
    } else {
        NO_GAME_MODE
    };
    set_first(game, action, VariableValue::Number(mode), 2837)
}

/// What case 177 stores outside a match.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:2837–2837
const NO_GAME_MODE: f64 = 0.0;

/// Case 331: variable A takes the match settings `$М1оAО`, the text the
/// server or the campaign's mode gives (libs/flash.js:3362,
/// screens/Campaign.js:565), `""` where it is declared (frame2.js:370).
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4216–4218
pub(crate) fn set_match_settings(game: &mut Game, action: Action) -> Result<(), Stop> {
    let settings = game.state.main_timeline.load_input.match_settings.clone();
    set_first(game, action, VariableValue::Text(settings), 4217)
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
        VariableValue::Undefined | VariableValue::Text(_) | VariableValue::Array(_) => {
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
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:5442–5442
const FIRING: f64 = 1.0;

/// See [`FIRING`].
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:5442–5442
const NOT_FIRING: f64 = 0.0;

/// Cases 187, 188, 189 and 495 to 497: variable A takes the login, the
/// name, the team, whether it fires, or the horizontal or vertical input
/// ([`CharacterField`]) of the character whose index variable B holds, in
/// play or not. A character that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2911–2919
/// Original: `$pАTIТ`, game/scripts/actions.js:5441–5449
pub(crate) fn set_character_field(
    game: &mut Game,
    action: Action,
    field: CharacterField,
) -> Result<(), Stop> {
    let line = match field {
        CharacterField::Login => 2912,
        CharacterField::Name => 2915,
        CharacterField::Team => 2918,
        CharacterField::HorizontalInput => 5445,
        CharacterField::VerticalInput => 5448,
        CharacterField::Firing => 5442,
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
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4559–4561
pub(crate) fn set_stability_of(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let stability = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(4560))?
        .stability;
    let name = name_of(first, 4560)?;
    write_variable(game.state, 4560, name, VariableValue::Number(stability));
    Ok(())
}

/// Case 148: variable A takes the match's room name `MP_room_name`, `""`
/// outside a match.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2567–2569
pub(crate) fn set_room_name(game: &mut Game, action: Action) -> Result<(), Stop> {
    let name = game.state.mp_room_name.clone();
    set_first(game, action, VariableValue::Text(name), 2568)
}

/// Cases 159 and 160: variable A takes who said the line that ran the
/// chat trigger, `user_says_id` (159), or the line, `user_says_text`
/// (160), as they are.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2632–2637
pub(crate) fn set_user_says(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let (value, line) = if case == USER_SAYS_ID_CASE {
        (game.state.user_says_id.clone(), 2633)
    } else {
        (game.state.user_says_text.clone(), 2636)
    };
    set_first(game, action, value, line)
}

/// The case that stores who said the line; 160 stores the line.
///
/// Original: case label of `$pАTIТ`, game/scripts/actions.js:2632–2632
const USER_SAYS_ID_CASE: u32 = 159;

/// Case 294: variable A takes the variable that variable B names.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3854–3858
pub(crate) fn copy_named_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let name =
        variable_at(game, action, Side::Second, 3856)?.to_text(&game.state.level_variables.arrays);
    let value = variable(game, &name, 3856)?;
    set_first(game, action, value, 3856)
}

/// Case 342: the variable that variable A names takes variable B. A and
/// B are the values the runner read before the `switch`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4299–4301
pub(crate) fn set_named_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let name = variable_of(game, &targets.0, 4300)?.to_text(&game.state.level_variables.arrays);
    let value = variable_of(game, &targets.1, 4300)?;
    write_variable(game.state, 4300, name, value);
    Ok(())
}

/// What cases 184 and 185 store for a character not in the match, `$Мelе`.
///
/// Original: `$Мelе`, game/_strings.js
const NO_CHARACTER: &str = "Empty";

/// Cases 184 and 185: variable A takes the login (184) or the name (185)
/// of character B, or `"Empty"` where it is not in the match. B is
/// converted and not written back.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2901–2906
pub(crate) fn set_character_name(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let line = if case == LOGIN_CASE {
        2902
    } else {
        2905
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
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:2901–2901
const LOGIN_CASE: u32 = 184;

/// `regions[v]`.
fn region_of<'world>(
    game: &'world mut Game,
    value: &TargetValue,
    line: u32,
) -> Result<&'world mut crate::region::Region, Stop> {
    value
        .slot()
        .and_then(|at| game.world.regions.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// Cases 118 and 119: variable A takes region B's left (118) or top
/// (119).
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2386–2394
pub(crate) fn set_region_corner(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let lines = if case == REGION_LEFT_CASE {
        (2387, 2388)
    } else {
        (2392, 2393)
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
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:2386–2386
const REGION_LEFT_CASE: u32 = 118;

/// Cases 120 and 121: region A's left (120) or top (121) becomes
/// `parseFloat` of variable B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2396–2404
pub(crate) fn move_region_to_variable(
    game: &mut Game,
    action: Action,
    case: u32,
) -> Result<(), Stop> {
    let lines = if case == REGION_LEFT_SET_CASE {
        (2397, 2398)
    } else {
        (2402, 2403)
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
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:2396–2396
const REGION_LEFT_SET_CASE: u32 = 120;

/// Case 122: variable A takes character B's health.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2406–2409
pub(crate) fn set_health_of(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = parse_integer(game.level, action, Side::Second, 2407)?;
    let health = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(2408))?
        .hea;
    set_first(game, action, VariableValue::Number(health), 2408)
}

/// What `$HрТМc[user_says_id]||mens[user_says_id]` gives cases 157 and
/// 158.
enum Speaker {
    /// Neither holds one: `undefined`.
    Nobody,
    /// The stand-in of a multiplayer slot (frame2.js:8239–8257), which has
    /// no login or name.
    StandIn,
    /// The character at this slot.
    Character(usize),
}

/// `$HрТМc[user_says_id]||mens[user_says_id]`. A `user_says_id` that is
/// a text or an array, which only a chat line of a match gives, stops at
/// `line`.
fn speaker(game: &Game, line: u32) -> Result<Speaker, Stop> {
    let at = match &game.state.user_says_id {
        VariableValue::Undefined => None,
        VariableValue::Number(number) => crate::atom::slot(*number),
        VariableValue::Text(_) | VariableValue::Array(_) => {
            return Err(Stop::Untranslated(line));
        }
    };
    let Some(at) = at else {
        return Ok(Speaker::Nobody);
    };
    let placeholders = &game.state.main_timeline.level_start.placeholder_players;
    if placeholders.get(at).copied().unwrap_or(false) {
        return Ok(Speaker::StandIn);
    }
    if game.world.mens.get(at).is_some() {
        return Ok(Speaker::Character(at));
    }
    Ok(Speaker::Nobody)
}

/// What case 157 stores where nobody said the line, `$оТTp`.
///
/// Original: `$оТTp`, game/_strings.js
const NOBODY_LOGIN: &str = ".nobody";

/// What case 158 stores where nobody said the line, `$Мelе`.
///
/// Original: `$Мelе`, game/_strings.js
const NOBODY_NAME: &str = "Empty";

/// The case that stores the speaker's login; 158 stores its name.
///
/// Original: case label of `$pАTIТ`, game/scripts/actions.js:2618–2618
const SPEAKER_LOGIN_CASE: u32 = 157;

/// Cases 157 and 158: variable A takes the login `login_name` (157) or
/// the name `nick` (158) of who said the line that ran the chat trigger,
/// `user_says_id`: the stand-in of its slot, which has neither
/// (`undefined`), or the character; with neither, `.nobody` (157) or
/// `Empty` (158). `player` is a `let` local of the case.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2618–2631
pub(crate) fn set_speaker_name(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let is_login = case == SPEAKER_LOGIN_CASE;
    let line = if is_login {
        2622
    } else {
        2629
    };
    let value = match speaker(game, line)? {
        Speaker::Nobody => {
            let text = if is_login {
                NOBODY_LOGIN
            } else {
                NOBODY_NAME
            };
            VariableValue::Text(String::from(text))
        }
        Speaker::StandIn => VariableValue::Undefined,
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
