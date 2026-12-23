//! Load and dump the whole game state of a sample of the game loop
//! `onEnterFrame` (frame2.js:38276–42104) that `tools/oracle/whole.ts`
//! records with `PB2_SCOPE=whole`: every global the frame and its callees
//! name, by the name `tools/oracle/replay-values.ts` gives it.
//!
//! A global or property this crate models is loaded into [`State`],
//! [`World`] or [`Level`] and read back after the frame; one it does not
//! model keeps its recorded value, so a change the original makes to it
//! fails the comparison.

mod backgrounds;
mod barrels;
mod box_debris;
mod bullet;
mod chat;
pub(crate) mod display;
mod doors;
pub(crate) mod effects;
mod flakes;
mod flares;
mod globals;
mod ignored;
pub(crate) mod locate;
pub(crate) mod mix;
mod objects;
pub(crate) mod riders;
pub(crate) mod sound;
pub(crate) mod subjects;
mod triggers;
mod values;

use pb2_game::atom::World;
use pb2_game::contact::{Events, State};
use pb2_game::map_load::level::Level;
use serde_json::{Map, Value};

pub(crate) use values::{ReplayResult, field, flag, is_number, number, object};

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
    share_global_object(&mut actual);
    Ok(actual)
}

/// The global object's properties that are also recorded as globals are
/// the same values: `globalThis.guns` is `guns`. Each such property takes
/// the global's value after the frame. Since the whole frame's scope
/// follows the trigger runner (actions.js:47), whose callees name
/// `globalThis.<name>`, the global object records lists such as `guns`.
fn share_global_object(actual: &mut Map<String, Value>) {
    for holder in GLOBAL_OBJECTS {
        let Some(Value::Object(global)) = actual.get(holder).cloned() else {
            continue;
        };
        let mut shared = global;
        for (name, value) in &mut shared {
            if let Some(found) = actual.get(name) {
                found.clone_into(value);
            }
        }
        actual.insert(holder.to_owned(), Value::Object(shared));
    }
}

/// The recorded objects whose properties are the globals: the global
/// object, and `root`, the main timeline, on which the game sets its
/// globals too.
const GLOBAL_OBJECTS: [&str; 2] = ["globalThis", "root"];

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
        _ if is_nan(expected) && is_nan(actual) => {}
        _ => found.push(format!(
            "{path}: expected {}, actual {}",
            shorten(expected),
            shorten(actual)
        )),
    }
}

/// Whether a recorded number is NaN. A script cannot tell one NaN from
/// another (only a typed array shows the bits): V8 keeps a NaN's bits
/// through its arithmetic, which this crate's `f64` does not repeat, so
/// two NaNs compare equal.
fn is_nan(value: &Value) -> bool {
    value
        .as_str()
        .filter(|text| text.len() == 16)
        .and_then(|text| u64::from_str_radix(text, 16).ok())
        .is_some_and(|bits| f64::from_bits(bits).is_nan())
}

/// A value as text of at most 200 characters.
fn shorten(value: &Value) -> String {
    let text = value.to_string();
    text.chars().take(200).collect()
}
