//! Load and dump the whole game state of a sample of the game loop
//! `onEnterFrame` (frame2.js:38276–42104) that `tools/oracle/whole.ts`
//! records with `PB2_SCOPE=whole`: every global the frame and its callees
//! name, by the name `tools/oracle/replay-values.ts` gives it.
//!
//! A global or property this crate models is loaded into [`State`],
//! [`World`] or [`Level`] and read back after the frame; one it does not
//! model keeps its recorded value, so a change the original makes to it
//! fails the comparison.

mod barrels;
mod bullet;
mod chat;
pub(crate) mod display;
mod doors;
pub(crate) mod effects;
mod flakes;
mod globals;
pub(crate) mod locate;
mod objects;
pub(crate) mod sound;
pub(crate) mod subjects;
mod values;

use pb2_game::atom::World;
use pb2_game::contact::{Events, State};
use pb2_game::map_load::level::Level;
use serde_json::{Map, Value};

pub(crate) use values::{ReplayResult, field, flag, number, object};

/// One sample's game state.
#[derive(Debug, Default)]
pub(crate) struct Game {
    pub(crate) state: State,
    pub(crate) world: World,
    pub(crate) level: Level,
}

/// The `var` locals of `onEnterFrame` (frame2.js:38276–42104) under the
/// names `replay-values.ts` gives them. The sampler reads each name in the
/// frame's scope, where such a local hides the global of the same name
/// that callees use (`i`, `i2`, `e`, `dx`, `dy`): its recorded value is the
/// local's, `undefined` at the frame's entry, and the local is gone when
/// the frame returns. They are neither loaded nor compared.
pub(crate) const FRAME_LOCALS: [&str; 19] = [
    "$HIсооо",
    "$pО0АIp",
    "old_x",
    "old_y",
    "i",
    "$оpМ1IМ",
    "$MМeОpA",
    "$ерoеoТ",
    "$HH1eeр",
    "dx",
    "dy",
    "$cТеМM",
    "$AH0cоI",
    "i2",
    "$eТoТНe",
    "e",
    "$сTс0eс",
    "target_frame",
    "$НАpОА1",
];

/// Load every recorded global of `input` this crate models; returns the
/// names of those it does not model, which keep their recorded value.
pub(crate) fn load(game: &mut Game, input: &Map<String, Value>) -> ReplayResult<Vec<String>> {
    let mut kept = Vec::new();
    let mut errors = Vec::new();
    for (key, value) in input {
        if FRAME_LOCALS.contains(&key.as_str()) {
            continue;
        }
        match globals::load_global(game, key, value, input) {
            Ok(true) => {}
            Ok(false) => kept.push(key.clone()),
            Err(error) => errors.push(format!("global {key}: {error}")),
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("\n    ").into());
    }
    Ok(kept)
}

/// The globals after the frame: each loaded one read back from the game
/// over its recorded value, each kept one as recorded before the frame.
pub(crate) fn dump(
    game: &mut Game,
    input: &Map<String, Value>,
    expected: &Map<String, Value>,
    events: &Events,
) -> ReplayResult<Map<String, Value>> {
    let mut actual = Map::new();
    for (key, before) in input {
        if FRAME_LOCALS.contains(&key.as_str()) {
            continue;
        }
        let after = expected.get(key).unwrap_or(before);
        let dumped = globals::dump_global(game, key, before, after, events)
            .map_err(|error| format!("global {key}: {error}"))?;
        actual.insert(key.clone(), dumped.unwrap_or_else(|| before.clone()));
    }
    Ok(actual)
}

/// The paths at which `actual` differs from `expected`, at most `limit`.
pub(crate) fn differences(expected: &Value, actual: &Value, limit: usize) -> Vec<String> {
    let mut found = Vec::new();
    collect_differences("", expected, actual, limit, &mut found);
    found
}

fn collect_differences(
    path: &str,
    expected: &Value,
    actual: &Value,
    limit: usize,
    found: &mut Vec<String>,
) {
    if found.len() >= limit {
        return;
    }
    match (expected, actual) {
        (Value::Array(wanted), Value::Array(produced)) if wanted.len() == produced.len() => {
            for (position, (wanted, produced)) in wanted.iter().zip(produced).enumerate() {
                collect_differences(
                    &format!("{path}[{position}]"),
                    wanted,
                    produced,
                    limit,
                    found,
                );
            }
        }
        (Value::Object(wanted), Value::Object(produced)) => {
            for (key, wanted) in wanted {
                match produced.get(key) {
                    Some(produced) => {
                        collect_differences(
                            &format!("{path}.{key}"),
                            wanted,
                            produced,
                            limit,
                            found,
                        );
                    }
                    None => found.push(format!("{path}.{key} missing, expected {wanted}")),
                }
            }
            for key in produced.keys().filter(|key| !wanted.contains_key(*key)) {
                found.push(format!("{path}.{key} not expected"));
            }
        }
        _ if expected == actual => {}
        _ => found.push(format!(
            "{path}: expected {}, actual {}",
            shorten(expected),
            shorten(actual)
        )),
    }
}

/// A value as text of at most 200 characters.
fn shorten(value: &Value) -> String {
    let text = value.to_string();
    text.chars().take(200).collect()
}
