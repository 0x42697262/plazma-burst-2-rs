//! The action that turns a gun's clip by a level variable.
use crate::integration::GunRotation;
use crate::site::Site;
use crate::trigger::target::TargetValue;
use crate::trigger::variables::variable_of;
use crate::trigger::{Game, Stop};

/// The property key `undefined` and the text `"undefined"` give, which
/// names the gun the loader built of `undefined`.
///
/// Original: ECMA-262 `ToPropertyKey(undefined)`
const UNDEFINED_KEY: &str = "undefined";

/// Case 469: the clip of gun A takes variable B as it is for its
/// `rotation`, a plain property: a text or `undefined` stays as it is,
/// which a shot of an unstable holder reads as a number. A and B are the
/// values the runner read before the `switch`, A not converted, so a text
/// that is not an index names no gun and throws (reading B cannot
/// throw, so it is read after the test); `undefined` names the gun the
/// loader built of `undefined`, where there is one.
///
/// # Incomplete
/// The plain object a thrown grenade leaves in the gun's slot, which would
/// take `rotation` as a new property, stops.
pub(crate) fn set_gun_rotation(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let names_undefined = match first {
        TargetValue::Undefined => true,
        TargetValue::Text(text) => text == UNDEFINED_KEY,
        TargetValue::Number(_) | TargetValue::Method => false,
    };
    if names_undefined && game.world.gun_at_undefined.is_some() {
        let value = variable_of(game, second, Site::SetGunRotation)?;
        let gun = game
            .world
            .gun_at_undefined
            .as_mut()
            .ok_or(Stop::Untranslated(Site::SetGunRotation))?;
        gun.rotation = GunRotation(value);
        return Ok(());
    }
    let exists = first
        .slot()
        .is_some_and(|at| game.world.guns.get(at).is_some());
    if !exists {
        return Err(Stop::Thrown(Site::SetGunRotation));
    }
    let value = variable_of(game, second, Site::SetGunRotation)?;
    let gun = first
        .slot()
        .and_then(|at| game.world.guns.get_mut(at))
        .ok_or(Stop::Thrown(Site::SetGunRotation))?;
    if gun.plain_object.is_some() {
        return Err(Stop::Untranslated(Site::SetGunRotation));
    }
    gun.rotation = GunRotation(value);
    Ok(())
}
