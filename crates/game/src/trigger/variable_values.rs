//! Actions that give a level variable a value from elsewhere: another
//! variable's text, the clock, the guns a character holds; and the one
//! that names the trigger a chat line runs.
use crate::level_variables::VariableValue;
use crate::number_text::number_to_string;
use crate::trigger::target::{Side, parse_integer, read, write};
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

/// `picken_by` of a gun nobody holds.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:4224–4224
const NOBODY: f64 = -1.0;

/// Case 314: variable A becomes 1 where character `$eАеА0(B)` is dying,
/// else 0; B is not written back, and a character that does not exist
/// throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4052–4056
pub(crate) fn set_dying(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = read(game.level, action, Side::Second, 4054)?.parse_integer();
    let dying = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(4054))?
        .dying;
    let (no, yes) = ANSWERS;
    let answer = if dying {
        yes
    } else {
        no
    };
    set_first(game, action, VariableValue::Number(answer), 4054)
}

/// Case 315: variable A becomes 0 where no character started the trigger,
/// else 1 where the one that did is dying, else 0.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4057–4064
pub(crate) fn set_initiator_dying(game: &mut Game, action: Action) -> Result<(), Stop> {
    let (no, yes) = ANSWERS;
    let initiator = game.state.trigger_player_initiator;
    if initiator == NOBODY {
        return set_first(game, action, VariableValue::Number(no), 4060);
    }
    let dying = crate::atom::slot(initiator)
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(4062))?
        .dying;
    let answer = if dying {
        yes
    } else {
        no
    };
    set_first(game, action, VariableValue::Number(answer), 4062)
}

/// The values cases 332 and 333 give: 0 for no, 1 for yes.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:4225–4238
const ANSWERS: (f64, f64) = (0.0, 1.0);

/// Cases 332 and 333: variable A becomes 1 where gun B is in its
/// holder's hand (332, its holder's `curwea` is the gun's `idd`) or is
/// held at all (333), else 0. A is written back as it is, B converted;
/// a gun, or a holder 332 reads, that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4219–4240
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub(crate) fn set_gun_held(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let is_in_hand_case = case == IN_HAND;
    let lines = if is_in_hand_case {
        (4221, 4222, 4224, 4225, 4227)
    } else {
        (4232, 4233, 4235, 4236, 4238)
    };
    let first = read(game.level, action, Side::First, lines.0)?;
    write(game.level, action, Side::First, first, lines.0)?;
    let second = parse_integer(game.level, action, Side::Second, lines.1)?;
    let gun = second
        .slot()
        .and_then(|at| game.world.guns.get(at))
        .ok_or(Stop::Thrown(lines.2))?;
    let (holder, idd) = (gun.picken_by, gun.idd);
    let mut is_free = holder == NOBODY;
    if is_in_hand_case && !is_free {
        let held = crate::atom::slot(holder)
            .and_then(|at| game.world.mens.get(at))
            .ok_or(Stop::Thrown(lines.2))?;
        is_free = held.curwea != idd;
    }
    let (no, yes) = ANSWERS;
    if is_free {
        return set_first(game, action, VariableValue::Number(no), lines.3);
    }
    set_first(game, action, VariableValue::Number(yes), lines.4)
}

/// The case that asks whether the gun is in hand; 333 asks whether it is
/// held.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:4219–4219
const IN_HAND: u32 = 332;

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

/// Case 248: variable A takes character B's vertical input `act_movey`;
/// B is converted and written back; a character that does not exist
/// throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3368–3372
pub(crate) fn set_vertical_input(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = parse_integer(game.level, action, Side::Second, 3369)?;
    let movey = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(3371))?
        .act_movey;
    set_first(game, action, VariableValue::Number(movey), 3371)
}

/// Case 186: variable A takes the team of character `$eАеА0(B)`; B is
/// converted and not written back; a character that does not exist
/// throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2907–2909
pub(crate) fn set_team_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = read(game.level, action, Side::Second, 2908)?.parse_integer();
    let team = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(2908))?
        .team;
    set_first(game, action, VariableValue::Number(team), 2908)
}

/// Case 247: variable A takes character B's horizontal input
/// `act_movex`; B is converted and written back; a character that does
/// not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3360–3367
pub(crate) fn set_horizontal_input(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = parse_integer(game.level, action, Side::Second, 3362)?;
    let movex = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(3364))?
        .act_movex;
    set_first(game, action, VariableValue::Number(movex), 3364)
}
