//! Actions that give a level variable a value from elsewhere: another
//! variable's text, the clock, the guns a character holds; and the one
//! that names the trigger a chat line runs.
use crate::level_variables::VariableValue;
use crate::number_text::number_to_string;
use crate::trigger::target::{Side, read};
use crate::trigger::variables::{name_of, set_first, variable, variable_at};
use crate::trigger::{Action, Game, Stop};
use alloc::string::String;

/// The separator between two guns in the text case 178 makes, `$10M0`.
///
/// Original: `$10M0`, game/scripts/actions.js:2849–2849
const GUN_SEPARATOR: &str = ";";

/// The separator between a gun's model, upgrade and team in the text case
/// 178 makes, `$oсМс`.
///
/// Original: `$oсМс`, game/scripts/actions.js:2851–2851
const PART_SEPARATOR: &str = "^";

/// The value `1-v` of case 153 subtracts from.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:2601–2601
const ONE: f64 = 1.0;

/// Case 152: variable A `+=` `""+` variable B: A becomes a text, its own
/// text and B's. `key` and `$HMТTТ` are `var` locals of the runner.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2592–2597
pub(crate) fn append_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let key = read(game.level, action, Side::First, 2593)?;
    let other = read(game.level, action, Side::Second, 2594)?;
    let key_name = name_of(&key, 2596)?;
    let current = variable(game, &key_name, 2596)?;
    let other_name = name_of(&other, 2596)?;
    let added = variable(game, &other_name, 2596)?;
    let mut joined = current.to_text(&game.state.level_variables.arrays);
    joined.push_str(&added.to_text(&game.state.level_variables.arrays));
    crate::level_variables::write_variable(game.state, 2596, key_name, VariableValue::Text(joined));
    Ok(())
}

/// Case 153: variable A becomes `1-A`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2599–2602
pub(crate) fn subtract_from_one(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, 2601)?;
    let value = VariableValue::Number(ONE - current.to_number(&game.state.level_variables.arrays));
    set_first(game, action, value, 2601)
}

/// Case 156: a chat line the local player says runs trigger A,
/// `user_says_trigger` (frame2.js:10476–10483). A is converted and not
/// written back; `undefined`, which the property here cannot hold,
/// stops.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2613–2616
pub(crate) fn set_chat_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let target = read(game.level, action, Side::First, 2615)?.parse_integer();
    game.level.user_says_trigger = target.to_held_number(2615)?;
    Ok(())
}

/// Case 178: variable A lists the guns character B holds, each
/// `model^upg^command`, separated by `;`. B goes to the global
/// `action_player_loop` (`$cpОlТ`), the loop index to `action_loop_index`;
/// `$1oОTМ` is a `var` local of the runner.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2840–2854
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original strict comparison and nested tests"
)]
pub(crate) fn list_held_guns(game: &mut Game, action: Action) -> Result<(), Stop> {
    let holder = read(game.level, action, Side::Second, 2841)?.parse_integer();
    game.state.action_player_loop = holder.to_held_number(2841)?;
    let mut listed = String::new();
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.gunstotal {
        let gun = crate::atom::slot(game.state.action_loop_index)
            .and_then(|at| game.world.guns.get(at))
            .ok_or(Stop::Thrown(2844))?;
        if gun.io {
            if gun.picken_by == game.state.action_player_loop {
                if !gun.forcars {
                    if !listed.is_empty() {
                        listed.push_str(GUN_SEPARATOR);
                    }
                    listed.push_str(&gun.model);
                    listed.push_str(PART_SEPARATOR);
                    listed.push_str(&number_to_string(gun.clip.upg));
                    listed.push_str(PART_SEPARATOR);
                    listed.push_str(&number_to_string(gun.command));
                }
            }
        }
        game.state.action_loop_index += 1.0;
    }
    set_first(game, action, VariableValue::Text(listed), 2853)
}

/// Case 348: variable A takes `getTimer()`. A is the value the runner
/// read before the `switch`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4370–4372
pub(crate) fn set_clock(
    game: &mut Game,
    targets: &(
        crate::trigger::target::TargetValue,
        crate::trigger::target::TargetValue,
    ),
) -> Result<(), Stop> {
    let name = name_of(&targets.0, 4371)?;
    let now = (game.clock.0)();
    crate::level_variables::write_variable(game.state, 4371, name, VariableValue::Number(now));
    Ok(())
}
