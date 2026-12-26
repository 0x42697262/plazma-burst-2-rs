//! Actions on level-wide values and characters' states read into
//! variables: the respawn timer's speed, the anonymous mode, the trigger
//! a joining player runs, limb breaking, a timer's count, a character's
//! dying flag and gun.
use crate::level_variables::{VariableValue, write_variable};
use crate::site::Site;
use crate::trigger::target::{Side, TargetValue, read};
use crate::trigger::variables::{name_of, variable_of};
use crate::trigger::{Action, Game, Stop};
use pb2_js_number::js_floor;

/// The case that turns the anonymous mode on; 208 turns it off.
const ANONYMOUS_ON_CASE: u32 = 207;

/// The text case 468 compares A with.
const FALSE_TEXT: &str = "false";

/// Case 194: the speed of the multiplayer respawn timer
/// `multiplayer_repsawn_timer_speed` becomes `parseFloat(A)`; A is not
/// written back.
pub(crate) fn set_respawn_speed(game: &mut Game, action: Action) -> Result<(), Stop> {
    let speed = read(game.level, action, Side::First, Site::SetRespawnSpeed)?.parse_float();
    game.level.multiplayer_repsawn_timer_speed = speed;
    Ok(())
}

/// Cases 207 and 208: `anonymous_mode` becomes true (207) or false
/// (208).
pub(crate) fn set_anonymous(game: &mut Game, case: u32) {
    game.state.anonymous_mode = case == ANONYMOUS_ON_CASE;
}

/// Case 228: `on_user_connected_trigger`, the trigger a player joining
/// the match runs, becomes `parse_integer(A)`, a number or `undefined`;
/// A is not written back. A method, which no action target holds (the
/// loader reads each target by a name no element's method has), stops.
pub(crate) fn set_connect_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let trigger =
        match read(game.level, action, Side::First, Site::SetConnectTrigger)?.parse_integer() {
            TargetValue::Number(number) => VariableValue::Number(number),
            TargetValue::Undefined => VariableValue::Undefined,
            TargetValue::Text(text) => VariableValue::Text(text),
            TargetValue::Method => return Err(Stop::Untranslated(Site::SetConnectTrigger)),
        };
    game.level.on_user_connected_trigger = trigger;
    Ok(())
}

/// Case 468: `limb_breaking_allowed` becomes whether A, the value the
/// runner read before the `switch`, loosely equals the text `false`.
///
/// # Quirk
/// The text `false` allows limb breaking and anything else forbids it.
pub(crate) fn set_limb_breaking(game: &mut Game, targets: &(TargetValue, TargetValue)) {
    game.state.limb_breaking_allowed = targets.0.loosely_equals_text(FALSE_TEXT);
}

/// Case 454: variable A takes `ticknew`, the ticks counted, of timer B;
/// A and B are the values the runner read before the `switch`. A text B
/// that names the array's `length` (a number) or a property every array
/// inherits (an object) has no `ticknew`: A takes `undefined`. A timer
/// that does not exist throws.
pub(crate) fn read_timer_ticks(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let key = crate::trigger::array_keys::of_target(second)
        .ok_or(Stop::Untranslated(Site::ReadTimerTicks))?;
    let ticks = match key {
        crate::trigger::array_keys::ArrayKey::Index(at) => VariableValue::Number(
            game.world
                .timers
                .get(at)
                .and_then(Option::as_ref)
                .ok_or(Stop::Thrown(Site::ReadTimerTicks))?
                .ticknew,
        ),
        crate::trigger::array_keys::ArrayKey::Length
        | crate::trigger::array_keys::ArrayKey::Inherited => VariableValue::Undefined,
        crate::trigger::array_keys::ArrayKey::Missing => {
            return Err(Stop::Thrown(Site::ReadTimerTicks));
        }
    };
    let name = name_of(first, Site::ReadTimerTicks)?;
    write_variable(game.state, Site::ReadTimerTicks, name, ticks);
    Ok(())
}

/// Which state of a character cases 544 and 552 read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CharacterState {
    /// Case 544: 1 while it is dying, else 0.
    Dying,
    /// Case 552: the gun it holds, `curwea`.
    Gun,
}

/// Cases 544 and 552: the runner's local B becomes `Math.floor` of
/// variable B, and variable A takes the dying flag (544, 1 or 0) or the
/// held gun `curwea` (552) of character `Math.floor(B)`. A character
/// that does not exist throws.
pub(crate) fn read_character_state(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    read_state: CharacterState,
) -> Result<(), Stop> {
    let line = match read_state {
        CharacterState::Dying => Site::ReadCharacterState1,
        CharacterState::Gun => Site::ReadCharacterState2,
    };
    let (first, second) = targets;
    let index =
        js_floor(variable_of(game, second, line)?.to_number(&game.state.level_variables.arrays));
    let character = crate::atom::slot(js_floor(index))
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(line))?;
    let value = match read_state {
        CharacterState::Dying => {
            let number = if character.dying {
                1.0
            } else {
                0.0
            };
            VariableValue::Number(number)
        }
        CharacterState::Gun => VariableValue::Number(character.curwea),
    };
    let name = name_of(first, line)?;
    write_variable(game.state, line, name, value);
    Ok(())
}
