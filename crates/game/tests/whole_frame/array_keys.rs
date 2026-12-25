//! The property `"undefined"` of the arrays of numbers the game writes at
//! an `undefined` index: the constraint arrays and the atom radii, which
//! `re_connect` and a trigger's rebuild of a thrown grenade's plain object
//! write (frame2.js:7191–7209, 9095–9100). `JSON.stringify` drops a
//! property of an array that is no index, so `replay-values.ts` gives
//! each as a global of its own, `<array>.undefined`: here
//! [`pb2_game::constraint::Chains::at_undefined`] and
//! [`pb2_game::atom::Atoms::arad_at_undefined`]. A clip at `guns.undefined`
//! is an object, which `replay-values.ts` does not give.

use crate::whole_frame::Game;
use crate::whole_frame::values::{ReplayResult, hex, number, script_json, script_value};
use pb2_game::constraint::ChainAtUndefined;
use serde_json::{Map, Value, json};

/// The suffix of an array's property `"undefined"` as a global.
const SUFFIX: &str = ".undefined";

/// The arrays of a constraint, in [`ChainAtUndefined`]'s order.
const CHAIN_ARRAYS: [&str; 6] = ["ch_p", "ch_c", "chdef", "chdamp", "chtypa", "chio"];

/// The atom radii.
const RADII: &str = "arad";

/// Whether `key` names an array's property `"undefined"`.
pub(crate) fn is_undefined_key(key: &str) -> bool {
    key.ends_with(SUFFIX)
}

/// A number that may be `undefined`, `None`.
fn maybe_number(value: &Value) -> ReplayResult<Option<f64>> {
    if crate::whole_frame::values::is_undefined(value) {
        return Ok(None);
    }
    Ok(Some(number(value)?))
}

/// Load the recorded `<array>.undefined` global `key`; `false` for an
/// array this crate does not model there, whose value is kept.
pub(crate) fn load(game: &mut Game, key: &str, value: &Value) -> ReplayResult<bool> {
    let Some(array) = key.strip_suffix(SUFFIX) else {
        return Ok(false);
    };
    if array == RADII {
        game.world.atoms.arad_at_undefined = Some(number(value)?);
        return Ok(true);
    }
    if !CHAIN_ARRAYS.contains(&array) {
        return Ok(false);
    }
    let chain = game
        .world
        .chains
        .at_undefined
        .get_or_insert_with(ChainAtUndefined::default);
    match array {
        "ch_p" => chain.ch_p = maybe_number(value)?,
        "ch_c" => chain.ch_c = maybe_number(value)?,
        "chdef" => chain.chdef = number(value)?,
        "chdamp" => chain.chdamp = number(value)?,
        "chtypa" => chain.chtypa = number(value)?,
        _ => chain.chio = script_value(value)?,
    }
    Ok(true)
}

/// Every modeled `<array>.undefined` after the frame, read from the game:
/// those the game wrote during the frame too.
pub(crate) fn dump(game: &Game, actual: &mut Map<String, Value>) {
    if let Some(radius) = game.world.atoms.arad_at_undefined {
        actual.insert(format!("{RADII}{SUFFIX}"), hex(radius));
    }
    let Some(chain) = game.world.chains.at_undefined else {
        return;
    };
    let undefined = || json!(["undefined"]);
    let values = [
        chain.ch_p.map_or_else(undefined, hex),
        chain.ch_c.map_or_else(undefined, hex),
        hex(chain.chdef),
        hex(chain.chdamp),
        hex(chain.chtypa),
        script_json(chain.chio),
    ];
    for (array, value) in CHAIN_ARRAYS.iter().zip(values) {
        actual.insert(format!("{array}{SUFFIX}"), value);
    }
}
