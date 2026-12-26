//! Actions on a character's switches and numbers from variables: its
//! fire key, ghost state, starting place, whether it can be hit and
//! drop guns, and its sword's life.
use crate::contact::Player;
use crate::level_variables::VariableValue;
use crate::site::Site;
use crate::trigger::target::{Side, TargetValue, parse_integer};
use crate::trigger::variables::{set_first, variable_of};
use crate::trigger::{Action, Game, Stop};
use pb2_js_number::js_floor;

/// `mens[index]`; one that does not exist throws at `line`.
fn character_mut<'world>(
    game: &'world mut Game,
    index: f64,
    line: Site,
) -> Result<&'world mut Player, Stop> {
    crate::atom::slot(index)
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// `Math.floor` of variable `name`.
fn floored_variable(game: &Game, name: &TargetValue, line: Site) -> Result<f64, Stop> {
    let value = variable_of(game, name, line)?;
    Ok(js_floor(
        value.to_number(&game.state.level_variables.arrays),
    ))
}

/// Case 249: variable A takes 1 while character B holds its fire key
/// (`act_fire`), else 0; B is converted and written back. A character
/// that does not exist throws.
pub(crate) fn read_fire_key(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = parse_integer(game.level, action, Side::Second, Site::ReadFireKey)?;
    let is_firing = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(Site::ReadFireKey))?
        .act_fire;
    let number = if is_firing {
        1.0
    } else {
        0.0
    };
    set_first(
        game,
        action,
        VariableValue::Number(number),
        Site::ReadFireKey,
    )
}

/// Cases 400 and 401: character `Math.floor` of variable A becomes a
/// ghost (400) or not (401, which shows it opaque again: `alpha` 1).
pub(crate) fn set_ghost_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    is_ghost: bool,
) -> Result<(), Stop> {
    let line = if is_ghost {
        Site::SetGhostByVariable1
    } else {
        Site::SetGhostByVariable2
    };
    let index = floored_variable(game, &targets.0, line)?;
    let character = character_mut(game, index, line)?;
    character.is_ghost = is_ghost;
    if !is_ghost {
        character.alpha = 1.0;
    }
    Ok(())
}

/// Case 402: character `Math.floor` of variable A goes back to where the
/// map put it (`startx`, `starty`), its clip only.
pub(crate) fn move_to_start(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let index = floored_variable(game, &targets.0, Site::MoveToStart)?;
    character_mut(game, index, Site::MoveToStart)?;
    let at = crate::atom::slot(index).ok_or(Stop::Thrown(Site::MoveToStart))?;
    let record = game
        .level
        .characters
        .get(at)
        .ok_or(Stop::Untranslated(Site::MoveToStart))?;
    let (horizontal, vertical) = (record.startx, record.starty);
    let character = character_mut(game, index, Site::MoveToStart)?;
    character.position_horizontal = horizontal;
    character.position_vertical = vertical;
    Ok(())
}

/// Which switch of a character cases 545 to 548 set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CharacterSwitch {
    /// Cases 546 (on) and 545 (off), `can_be_hit`.
    Hittable,
    /// Cases 548 (on) and 547 (off), `can_drop_guns`.
    DropsGuns,
}

/// Cases 545 to 548: character `Math.floor` of variable A can (or not)
/// be hit, or drop its guns.
pub(crate) fn set_character_switch(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    switch: CharacterSwitch,
    is_on: bool,
) -> Result<(), Stop> {
    let index = floored_variable(game, &targets.0, Site::SetCharacterSwitch)?;
    let character = character_mut(game, index, Site::SetCharacterSwitch)?;
    match switch {
        CharacterSwitch::Hittable => character.can_be_hit = is_on,
        CharacterSwitch::DropsGuns => character.can_drop_guns = is_on,
    }
    Ok(())
}

/// How cases 452 and 554 name the character whose sword life they set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SwordOwner {
    /// Case 452: the value of variable A as the key of `mens`.
    VariableKey,
    /// Case 554: `Math.floor` of variable A.
    FlooredVariable,
}

/// Cases 452 and 554: a character's `sword_life` becomes `Number` (the
/// runner's `parseFloat`) of variable B. The character is read before
/// the variable; one that does not exist throws at the write.
pub(crate) fn set_sword_life_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    owner: SwordOwner,
) -> Result<(), Stop> {
    let line = match owner {
        SwordOwner::VariableKey => Site::SetSwordLifeByVariable1,
        SwordOwner::FlooredVariable => Site::SetSwordLifeByVariable2,
    };
    let (first, second) = targets;
    let owner_slot = match owner {
        SwordOwner::VariableKey => {
            let key = variable_of(game, first, line)?;
            variable_key_slot(&key, line)?
        }
        SwordOwner::FlooredVariable => crate::atom::slot(floored_variable(game, first, line)?),
    };
    let sword_life =
        variable_of(game, second, line)?.parse_float(&game.state.level_variables.arrays);
    owner_slot
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(line))?
        .sword_life = sword_life;
    Ok(())
}

/// The element of `mens` a variable's value names as a key: a number
/// that is an index, or the canonical text of one; `None` where the
/// lookup reads `undefined`. A text that names no index names a property
/// of the array, and an array its joined text: not modeled, they stop at
/// `line`. A plain object names `"[object Object]"`, which no array has.
fn variable_key_slot(value: &VariableValue, line: Site) -> Result<Option<usize>, Stop> {
    match value {
        VariableValue::Undefined | VariableValue::Object(_) => Ok(None),
        VariableValue::Number(number) => Ok(crate::atom::slot(*number)),
        VariableValue::Text(text) => {
            let key = TargetValue::Text(text.clone());
            if key.slot().is_none() {
                return Err(Stop::Untranslated(line));
            }
            Ok(key.slot())
        }
        VariableValue::Array(_) => Err(Stop::Untranslated(line)),
    }
}

/// Case 325: variable A takes the text of variable B with the level's
/// variables written in.
pub(crate) fn write_in_variables(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value =
        crate::trigger::variables::variable_at(game, action, Side::Second, Site::WriteInVariables)?;
    let text = value.to_text(&game.state.level_variables.arrays);
    let replaced =
        crate::level_variables::replace_with_variables(&game.state.level_variables, &text);
    set_first(
        game,
        action,
        VariableValue::Text(replaced),
        Site::WriteInVariables,
    )
}

/// Which count case 275 and 276 compare with the custom images
/// requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImageCount {
    /// Case 275, `images_finished_loading`.
    Finished,
    /// Case 276, `images_ready_to_render`.
    Ready,
}

/// Cases 275 and 276: the rest of the trigger is skipped while fewer
/// custom images finished loading (275) or are ready to draw (276) than
/// were requested.
pub(crate) fn skip_until_images(
    game: &mut Game,
    runner: &mut crate::trigger::Runner,
    action: Action,
    count: ImageCount,
) -> Result<(), Stop> {
    let start = &game.state.main_timeline.level_start;
    let done = match count {
        ImageCount::Finished => start.images_finished_loading,
        ImageCount::Ready => start.images_ready_to_render,
    };
    if done < game.level.custom_images_requested {
        crate::trigger::variables::skip_rest(game, action, runner, Site::SkipUntilImages)?;
    }
    Ok(())
}

/// Case 366: door `Math.floor(A)` moves at most `Number` (the runner's
/// `parseFloat`) of variable B a tick, `maxspeed`. A door that does not
/// exist throws at the write.
pub(crate) fn set_door_speed_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = js_floor(first.to_number());
    let speed = variable_of(game, second, Site::SetDoorSpeedByVariable)?
        .parse_float(&game.state.level_variables.arrays);
    crate::atom::slot(index)
        .and_then(|at| game.level.doors.get_mut(at))
        .ok_or(Stop::Thrown(Site::SetDoorSpeedByVariable))?
        .maxspeed = speed;
    Ok(())
}

/// Case 367: timer `Math.floor(A)` waits `Math.floor` of variable B
/// ticks between calls, `ddelay`. A timer that does not exist throws at
/// the write.
pub(crate) fn set_timer_delay_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = js_floor(first.to_number());
    let delay = floored_variable(game, second, Site::SetTimerDelayByVariable)?;
    crate::atom::slot(index)
        .and_then(|at| game.world.timers.get_mut(at))
        .and_then(Option::as_mut)
        .ok_or(Stop::Thrown(Site::SetTimerDelayByVariable))?
        .ddelay = delay;
    Ok(())
}
