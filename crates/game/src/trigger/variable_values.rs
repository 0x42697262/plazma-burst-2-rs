//! Actions that give a level variable a value from elsewhere: another
//! variable's text, the clock, the guns a character holds; and the one
//! that names the trigger a chat line runs.
use crate::level_variables::VariableValue;
use crate::number_text::number_to_string;
use crate::site::Site;
use crate::trigger::target::{Side, parse_integer, read, write};
use crate::trigger::variables::{name_of, set_first, variable, variable_at};
use crate::trigger::{Action, Game, Stop};
use alloc::string::String;

/// The separator between two guns in the text case 178 makes,
/// `gun_separator`.
const GUN_SEPARATOR: &str = ";";

/// The separator between a gun's model, upgrade and team in the text case
/// 178 makes, `part_separator`.
const PART_SEPARATOR: &str = "^";

/// The value `1-v` of case 153 subtracts from.
const ONE: f64 = 1.0;

/// Case 152: variable A `+=` `""+` variable B: A becomes a text, its own
/// text and B's. `key` and `array_key` are `var` locals of the runner.
pub(crate) fn append_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let key = read(game.level, action, Side::First, Site::AppendVariable1)?;
    let other = read(game.level, action, Side::Second, Site::AppendVariable2)?;
    let key_name = name_of(&key, Site::AppendVariable3)?;
    let current = variable(game, &key_name, Site::AppendVariable3)?;
    let other_name = name_of(&other, Site::AppendVariable3)?;
    let added = variable(game, &other_name, Site::AppendVariable3)?;
    let mut joined = current.to_text(&game.state.level_variables.arrays);
    joined.push_str(&added.to_text(&game.state.level_variables.arrays));
    crate::level_variables::write_variable(
        game.state,
        Site::AppendVariable3,
        key_name,
        VariableValue::Text(joined),
    );
    Ok(())
}

/// Case 153: variable A becomes `1-A`.
pub(crate) fn subtract_from_one(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, Site::SubtractFromOne)?;
    let value = VariableValue::Number(ONE - current.to_number(&game.state.level_variables.arrays));
    set_first(game, action, value, Site::SubtractFromOne)
}

/// Case 156: a chat line the local player says runs trigger A,
/// `user_says_trigger`. A is converted and not written back;
/// `undefined`, which the property here cannot hold, stops.
pub(crate) fn set_chat_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let target = read(game.level, action, Side::First, Site::SetChatTrigger)?.parse_integer();
    game.level.user_says_trigger = target.to_held_number(Site::SetChatTrigger)?;
    Ok(())
}

/// Case 178: variable A lists the guns character B holds, each
/// `model^upg^command`, separated by `;`. B goes to the global
/// `action_player_loop`, the loop index to `action_loop_index`;
/// `weapon_list_text` is a `var` local of the runner.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original strict comparison and nested tests"
)]
pub(crate) fn list_held_guns(game: &mut Game, action: Action) -> Result<(), Stop> {
    let holder = read(game.level, action, Side::Second, Site::ListHeldGuns1)?.parse_integer();
    game.state.action_player_loop = holder.to_held_number(Site::ListHeldGuns1)?;
    let mut listed = String::new();
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.gunstotal {
        let gun = crate::atom::slot(game.state.action_loop_index)
            .and_then(|at| game.world.guns.get(at))
            .ok_or(Stop::Thrown(Site::ListHeldGuns2))?;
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
    set_first(
        game,
        action,
        VariableValue::Text(listed),
        Site::ListHeldGuns3,
    )
}

/// `picken_by` of a gun nobody holds.
const NOBODY: f64 = -1.0;

/// Case 314: variable A becomes 1 where character `parse_integer(B)` is
/// dying, else 0; B is not written back, and a character that does not
/// exist throws.
pub(crate) fn set_dying(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = read(game.level, action, Side::Second, Site::SetDying)?.parse_integer();
    let dying = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(Site::SetDying))?
        .dying;
    let (no, yes) = ANSWERS;
    let answer = if dying {
        yes
    } else {
        no
    };
    set_first(game, action, VariableValue::Number(answer), Site::SetDying)
}

/// Case 315: variable A becomes 0 where no character started the trigger,
/// else 1 where the one that did is dying, else 0.
pub(crate) fn set_initiator_dying(game: &mut Game, action: Action) -> Result<(), Stop> {
    let (no, yes) = ANSWERS;
    let initiator = game.state.trigger_player_initiator;
    if initiator == NOBODY {
        return set_first(
            game,
            action,
            VariableValue::Number(no),
            Site::SetInitiatorDying1,
        );
    }
    let dying = crate::atom::slot(initiator)
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(Site::SetInitiatorDying2))?
        .dying;
    let answer = if dying {
        yes
    } else {
        no
    };
    set_first(
        game,
        action,
        VariableValue::Number(answer),
        Site::SetInitiatorDying2,
    )
}

/// The values cases 332 and 333 give: 0 for no, 1 for yes.
const ANSWERS: (f64, f64) = (0.0, 1.0);

/// Cases 332 and 333: variable A becomes 1 where gun B is in its
/// holder's hand (332, its holder's `curwea` is the gun's `idd`) or is
/// held at all (333), else 0. A is written back as it is, B converted;
/// a gun, or a holder 332 reads, that does not exist throws.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub(crate) fn set_gun_held(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let is_in_hand_case = case == IN_HAND;
    let lines = if is_in_hand_case {
        (
            Site::SetGunHeld1,
            Site::SetGunHeld2,
            Site::SetGunHeld3,
            Site::SetGunHeld4,
            Site::SetGunHeld5,
        )
    } else {
        (
            Site::SetGunHeld6,
            Site::SetGunHeld7,
            Site::SetGunHeld8,
            Site::SetGunHeld9,
            Site::SetGunHeld10,
        )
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
const IN_HAND: u32 = 332;

/// Case 348: variable A takes `getTimer()`. A is the value the runner
/// read before the `switch`.
pub(crate) fn set_clock(
    game: &mut Game,
    targets: &(
        crate::trigger::target::TargetValue,
        crate::trigger::target::TargetValue,
    ),
) -> Result<(), Stop> {
    let name = name_of(&targets.0, Site::SetClock)?;
    let now = (game.clock.0)();
    crate::level_variables::write_variable(
        game.state,
        Site::SetClock,
        name,
        VariableValue::Number(now),
    );
    Ok(())
}

/// Case 248: variable A takes character B's vertical input `act_movey`;
/// B is converted and written back; a character that does not exist
/// throws.
pub(crate) fn set_vertical_input(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = parse_integer(game.level, action, Side::Second, Site::SetVerticalInput1)?;
    let movey = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(Site::SetVerticalInput2))?
        .act_movey;
    set_first(
        game,
        action,
        VariableValue::Number(movey),
        Site::SetVerticalInput2,
    )
}

/// Case 186: variable A takes the team of character
/// `parse_integer(B)`; B is converted and not written back; a
/// character that does not exist throws.
pub(crate) fn set_team_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = read(game.level, action, Side::Second, Site::SetTeamVariable)?.parse_integer();
    let team = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(Site::SetTeamVariable))?
        .team;
    set_first(
        game,
        action,
        VariableValue::Number(team),
        Site::SetTeamVariable,
    )
}

/// Case 247: variable A takes character B's horizontal input
/// `act_movex`; B is converted and written back; a character that does
/// not exist throws.
pub(crate) fn set_horizontal_input(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = parse_integer(game.level, action, Side::Second, Site::SetHorizontalInput1)?;
    let movex = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(Site::SetHorizontalInput2))?
        .act_movex;
    set_first(
        game,
        action,
        VariableValue::Number(movex),
        Site::SetHorizontalInput2,
    )
}

/// Case 531: variable A lists the guns of the character `to_int` of
/// variable B holds, as case 178 does, comparing the holder loosely; B's
/// number goes to the global `action_player_loop`, the loop index to
/// `action_loop_index`; `weapon_list_text` is a `var` local of the
/// runner. A and B are the values the runner read before the `switch`.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original loose comparison and nested tests"
)]
pub(crate) fn list_held_guns_by_variable(
    game: &mut Game,
    targets: &(
        crate::trigger::target::TargetValue,
        crate::trigger::target::TargetValue,
    ),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let name = name_of(second, Site::ListHeldGunsByVariable1)?;
    let holder = variable(game, &name, Site::ListHeldGunsByVariable1)?
        .to_number(&game.state.level_variables.arrays);
    game.state.action_player_loop = pb2_js_number::js_floor(holder);
    let mut listed = String::new();
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.gunstotal {
        let gun = crate::atom::slot(game.state.action_loop_index)
            .and_then(|at| game.world.guns.get(at))
            .ok_or(Stop::Thrown(Site::ListHeldGunsByVariable2))?;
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
    let name = name_of(first, Site::ListHeldGunsByVariable3)?;
    crate::level_variables::write_variable(
        game.state,
        Site::ListHeldGunsByVariable3,
        name,
        VariableValue::Text(listed),
    );
    Ok(())
}
