//! Actions on what the match settings and players give: the weapon slots
//! a respawn brings guns of, and the list of the match's players.
use crate::level_variables::{VariableValue, write_variable};
use crate::site::Site;
use crate::trigger::target::TargetValue;
use crate::trigger::variables::{name_of, variable};
use crate::trigger::{Game, Stop};
use alloc::string::String;
use alloc::vec::Vec;

/// The space the slot text loses.
const SPACE: &str = " ";

/// The separator of the slots.
const SLOT_SEPARATOR: &str = ",";

/// The `chat_name` of a match slot nobody holds.
const EMPTY_SLOT: &str = "Empty";

/// The `chat_name` of a player who has not sent a nickname yet.
const PENDING_NICKNAME: &str = "pending nickname...";

/// Case 380: `dm_slots_on_spawn` becomes the texts of variable A split at
/// commas, its spaces taken out: `split(" ").join("").split(",")`. No
/// gun's weapon number strictly equals a text, so a respawn brings no
/// gun after it. A is the value the runner read before the `switch`; a
/// value that is no text has no `split` and throws.
pub(crate) fn set_spawn_slots(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let name = name_of(&targets.0, Site::SetSpawnSlots)?;
    let value = variable(game, &name, Site::SetSpawnSlots)?;
    let VariableValue::Text(text) = value else {
        return Err(Stop::Thrown(Site::SetSpawnSlots));
    };
    let joined = text.replace(SPACE, "");
    game.level.dm_slots_on_spawn = joined
        .split(SLOT_SEPARATOR)
        .map(|part| VariableValue::Text(String::from(part)))
        .collect::<Vec<_>>();
    Ok(())
}

/// `chat_name!="Empty"&&chat_name!="pending nickname..."`: `undefined`
/// (no name given) passes; a number compares as a number with the texts'
/// NaN; an array or object as its text.
fn is_named(name: Option<&VariableValue>, arrays: &[crate::level_variables::ScriptArray]) -> bool {
    let Some(value) = name else {
        return true;
    };
    match value {
        VariableValue::Undefined | VariableValue::Number(_) => true,
        VariableValue::Text(_)
        | VariableValue::Array(_)
        | VariableValue::Object(_)
        | VariableValue::Inherited(_) => {
            let text = value.to_text(arrays);
            text != EMPTY_SLOT && text != PENDING_NICKNAME
        }
    }
}

/// Case 508: variable A becomes `[]`, then for each slot of the match,
/// `i4` from 0 below `slots_total` (0 outside a match), whose character's
/// `chat_name` is neither `"Empty"` nor `"pending nickname..."`, `+=` the
/// slot number: the empty array's text is `""`, so the variable becomes
/// the text of the slot numbers one after another. A is the value the
/// runner read before the `switch`; a slot without a character throws.
pub(crate) fn list_named_players(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let name = name_of(&targets.0, Site::ListNamedPlayers1)?;
    let empty = game.state.level_variables.new_array(Vec::new());
    write_variable(
        game.state,
        Site::ListNamedPlayers1,
        name.clone(),
        VariableValue::Array(empty),
    );
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.slots_total {
        let at = crate::atom::slot(game.state.i4)
            .filter(|at| game.world.mens.get(*at).is_some())
            .ok_or(Stop::Thrown(Site::ListNamedPlayers2))?;
        let chat_name = game
            .level
            .characters
            .get(at)
            .and_then(|character| character.chat_name.as_ref());
        if is_named(chat_name, &game.state.level_variables.arrays) {
            let current = variable(game, &name, Site::ListNamedPlayers3)?;
            let added = current.plus_number(game.state.i4, &game.state.level_variables.arrays);
            write_variable(game.state, Site::ListNamedPlayers3, name.clone(), added);
        }
        game.state.i4 += 1.0;
    }
    Ok(())
}
