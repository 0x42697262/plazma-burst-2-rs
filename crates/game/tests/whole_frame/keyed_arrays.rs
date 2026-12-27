//! The properties that are no index of the arrays of numbers a trigger
//! stores into at any number key (`wax`, `way`, `wadamage` and
//! `lamps_power2`, [`pb2_game::number_array::NumberArray`]), such as
//! `NaN` or `-1`. `JSON.stringify` drops them, so `replay-values.ts`
//! gives each as a global of its own, `<array>.<key>` (`<array>.undefined`
//! is `crate::whole_frame::array_keys`').

use crate::whole_frame::Game;
use crate::whole_frame::values::{ReplayResult, hex, number};
use pb2_game::number_array::NumberArray;
use serde_json::{Map, Value};

/// The arrays, by the name a sample gives them.
const ARRAYS: [&str; 4] = ["wax", "way", "wadamage", "lamps_power2"];

/// The key `undefined`, which `crate::whole_frame::array_keys` loads.
const UNDEFINED_KEY: &str = "undefined";

/// The array a global's name names and the property after its first dot.
fn split(key: &str) -> Option<(&'static str, &str)> {
    let (array, property) = key.split_once('.')?;
    let found = ARRAYS.iter().find(|name| **name == array)?;
    if property == UNDEFINED_KEY {
        return None;
    }
    Some((found, property))
}

/// The array of the game a name gives.
fn array_mut<'game>(game: &'game mut Game, name: &str) -> Option<&'game mut NumberArray> {
    match name {
        "wax" => Some(&mut game.world.water.wax),
        "way" => Some(&mut game.world.water.way),
        "wadamage" => Some(&mut game.world.water.wadamage),
        "lamps_power2" => Some(&mut game.state.lamps_power2),
        _ => None,
    }
}

/// Load the recorded global `<array>.<key>`; `false` for any other.
pub(crate) fn load(game: &mut Game, key: &str, value: &Value) -> ReplayResult<bool> {
    let Some((name, property)) = split(key) else {
        return Ok(false);
    };
    let array = array_mut(game, name).ok_or("keyed array")?;
    array.store_property(property.to_owned(), number(value)?);
    Ok(true)
}

/// Every property of the arrays after the frame, read from the game.
pub(crate) fn dump(game: &mut Game, actual: &mut Map<String, Value>) {
    for name in ARRAYS {
        let Some(array) = array_mut(game, name) else {
            continue;
        };
        for (property, value) in array.properties() {
            actual.insert(format!("{name}.{property}"), hex(*value));
        }
    }
}
