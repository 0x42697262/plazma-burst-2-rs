//! Actions on the values a map carries to a later map of the page:
//! `carried_values` and `carried_value_maps`, plain objects kept as the
//! level's variables are, which no level start empties.
use crate::level_variables::{LevelVariables, VariableValue, read_variable, store_property};
use crate::site::Site;
use crate::trigger::target::{Side, TargetValue, read};
use crate::trigger::variables::{name_of, skip_rest, variable};
use crate::trigger::{Action, Game, Runner, Stop};
use alloc::format;

/// The separator case 230 puts around the map ids and the map id it
/// looks for.
const SEPARATOR: &str = ",";

/// Case 161: both objects become new empty ones (`{}`), the values
/// first.
pub(crate) fn forget_carried(game: &mut Game) {
    game.state.carried_values = LevelVariables::default();
    game.state.carried_value_maps = LevelVariables::default();
}

/// Case 162: `carried_value_maps[A]` takes `map_id` and `carried_values[A]`
/// variable B; A is the target as it is, by its text.
///
/// # Incomplete
/// A variable that holds an array or a plain object, which the carried
/// values would keep past the level whose arrays and objects the
/// [`crate::level_variables::ArrayId`] and
/// [`crate::level_variables::ObjectId`] name, stops at its store.
pub(crate) fn carry_value(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::CarryValue1)?;
    let key = name_of(&first, Site::CarryValue1)?;
    let map_id = VariableValue::Text(game.state.map_id.clone());
    store_property(
        &mut game.state.variable_store_caches,
        &mut game.state.carried_value_maps,
        (Site::CarryValue1, key),
        map_id,
    );
    let first = read(game.level, action, Side::First, Site::CarryValue2)?;
    let key = name_of(&first, Site::CarryValue2)?;
    let second = read(game.level, action, Side::Second, Site::CarryValue2)?;
    let name = name_of(&second, Site::CarryValue2)?;
    let value = variable(game, &name, Site::CarryValue2)?;
    if matches!(value, VariableValue::Array(_) | VariableValue::Object(_)) {
        return Err(Stop::Untranslated(Site::CarryValue2));
    }
    store_property(
        &mut game.state.variable_store_caches,
        &mut game.state.carried_values,
        (Site::CarryValue2, key),
        value,
    );
    Ok(())
}

/// Case 163: variable B takes `carried_values[A]`; A is the target as it
/// is, by its text. A name the object inherits from `Object.prototype`
/// stops.
pub(crate) fn take_carried_value(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = read(game.level, action, Side::Second, Site::TakeCarriedValue)?;
    let name = name_of(&second, Site::TakeCarriedValue)?;
    let first = read(game.level, action, Side::First, Site::TakeCarriedValue)?;
    let key = name_of(&first, Site::TakeCarriedValue)?;
    let value = read_variable(&game.state.carried_values, &key)
        .ok_or(Stop::Untranslated(Site::TakeCarriedValue))?;
    crate::level_variables::write_variable(game.state, Site::TakeCarriedValue, name, value);
    Ok(())
}

/// Case 230: the rest of the trigger is skipped unless the map id kept
/// for value A is one of the comma-separated map ids B, compared in lower
/// case on B's side only (`(","+B.toLowerCase()+",").indexOf(","+id+",")`).
/// B that is no text has no `toLowerCase` and throws; a name the object
/// inherits from `Object.prototype` stops.
pub(crate) fn skip_unless_carried_from(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
) -> Result<(), Stop> {
    let second = read(
        game.level,
        action,
        Side::Second,
        Site::SkipUnlessCarriedFrom1,
    )?;
    let lower = match second {
        TargetValue::Text(text) => text.to_lowercase(),
        TargetValue::Undefined | TargetValue::Number(_) | TargetValue::Method => {
            return Err(Stop::Thrown(Site::SkipUnlessCarriedFrom1));
        }
    };
    let listed = format!("{SEPARATOR}{lower}{SEPARATOR}");
    let first = read(
        game.level,
        action,
        Side::First,
        Site::SkipUnlessCarriedFrom2,
    )?;
    let key = name_of(&first, Site::SkipUnlessCarriedFrom2)?;
    let kept = read_variable(&game.state.carried_value_maps, &key)
        .ok_or(Stop::Untranslated(Site::SkipUnlessCarriedFrom2))?
        .to_text(&game.state.level_variables.arrays);
    let wanted = format!("{SEPARATOR}{kept}{SEPARATOR}");
    if !listed.contains(&wanted) {
        skip_rest(game, action, runner, Site::SkipUnlessCarriedFrom3)?;
    }
    Ok(())
}
