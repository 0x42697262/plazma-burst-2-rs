//! Load and dump the whole game state of a sample of the game loop
//! `onEnterFrame` that `tools/oracle/whole.ts` records with
//! `PB2_SCOPE=whole`: every global the frame and its callees name, by the
//! name `tools/oracle/replay-values.ts` gives it.
//!
//! A global or property this crate models is loaded into [`State`],
//! [`World`] or [`Level`] and read back after the frame; one it does not
//! model keeps its recorded value, so a change the original makes to it
//! fails the comparison.

mod array_keys;
mod attachments;
mod backgrounds;
mod barrels;
mod box_debris;
mod bullet;
mod chat;
mod chat_box;
mod decors;
pub(crate) mod display;
pub(crate) mod doors;
pub(crate) mod effects;
mod filters;
mod flakes;
mod flares;
mod globals;
pub(crate) mod hud;
mod ignored;
mod keyed_arrays;
mod light_map;
pub(crate) mod locate;
pub(crate) mod mix;
mod multiplayer;
pub(crate) mod network;
mod objects;
mod report;
pub(crate) mod riders;
pub(crate) mod screens;
mod server_positions;
mod songs;
pub(crate) mod sound;
pub(crate) mod subjects;
pub(crate) mod timers;
pub(crate) mod trigger_sprites;
mod triggers;
mod values;
mod variables;
mod water_clips;

use pb2_game::atom::World;
use pb2_game::contact::{Events, State};
use pb2_game::map_load::level::Level;
use serde_json::{Map, Value};

pub(crate) use values::{ReplayResult, field, flag, hex, is_number, number, object};

/// One sample's game state.
#[derive(Debug, Default, Clone)]
pub(crate) struct Game {
    pub(crate) state: State,
    pub(crate) world: World,
    pub(crate) level: Level,
}

/// The `var` locals of `onEnterFrame` under the names `replay-values.ts`
/// gives them. The sampler reads each name in the frame's scope, where such
/// a local hides the global of the same name that callees use (`i`, `i2`,
/// `e`, `dx`, `dy`): its recorded value is the local's, `undefined` at the
/// frame's entry, and the local is gone when the frame returns. They are
/// neither loaded nor compared; nor is `door_sound_slots`, which
/// replay-values.ts adds: the `vol3d` slot each door's channel shares (see
/// `sound::follow_door_channels`).
pub(crate) const FRAME_LOCALS: [&str; 20] = [
    "@look_horizontal",
    "@look_vertical",
    "old_x",
    "old_y",
    "i",
    "@discretion_horizontal",
    "@discretion_vertical",
    "@door_speed_horizontal",
    "@door_speed_vertical",
    "dx",
    "dy",
    "@distance",
    "@allow_reload",
    "i2",
    "@gun_reload_pending",
    "e",
    "@target_frame",
    "target_frame",
    "@chat_target_alpha",
    "door_sound_slots",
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
        if key == filters::COLOR_FILTER || key == filters::ALIAS || key == attachments::ATTACHMENTS
        {
            continue;
        }
        if key == water_clips::WATER_CLIPS {
            if let Err(error) = water_clips::load(game, value) {
                errors.push(format!("global {key}: {error}"));
            }
            continue;
        }
        match keyed_arrays::load(game, key, value) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(error) => {
                errors.push(format!("global {key}: {error}"));
                continue;
            }
        }
        if array_keys::is_undefined_key(key) {
            match array_keys::load(game, key, value) {
                Ok(true) => {}
                Ok(false) => kept.push(key.clone()),
                Err(error) => errors.push(format!("global {key}: {error}")),
            }
            continue;
        }
        match crate::whole_frame::trigger_sprites::load(game, key, input) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(error) => {
                errors.push(format!("global {key}: {error}"));
                continue;
            }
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
    if input.contains_key(CACHED_MAPS) {
        game.state.cached_maps.clone_from(campaign_maps()?);
    }
    filters::load(game, input)?;
    attachments::load(game, input)?;
    crate::whole_frame::variables::share_carried(
        &mut game.state.carried_values,
        &mut game.state.level_variables,
        input.get(crate::whole_frame::variables::CARRIED_ALIASES),
    )?;
    crate::whole_frame::objects::settle_gun_owners(&mut game.world);
    crate::whole_frame::screens::settle_frame_change(&mut game.state);
    game.state.sound_mix.stranded_callback =
        crate::whole_frame::sound::is_stranded(input).unwrap_or(false);
    crate::whole_frame::sound::load_beep_channel(&mut game.state, input)?;
    crate::whole_frame::barrels::load_start_barrels(&mut game.level, input)?;
    crate::whole_frame::multiplayer::seed_coop_state(&mut game.state, input)?;
    crate::whole_frame::multiplayer::load_voice_stop_times(&mut game.level, input)?;
    if let Some(lines) = input.get(objects::CURSOR_LINES) {
        objects::load_cursor_lines(&mut game.state, lines)?;
    }
    game.world.atom_hash.keys_hold_doubles = holds_doubles(input.get("atom_hash_keys"));
    Ok(kept)
}

/// The page's held maps, `cached_maps`: an array with named properties
/// only, which the sample records as `[]` (decoding keeps an array's
/// elements). Its texts are the campaign's levels the page's script
/// gives, which `maps/campaign` holds (`tools/fetch_campaign --check`
/// compares them with the pinned build).
const CACHED_MAPS: &str = "cached_maps";

/// The campaign's levels, `c0a` to `c41a`, read once.
fn campaign_maps() -> ReplayResult<&'static Vec<(String, String)>> {
    static MAPS: std::sync::OnceLock<Result<Vec<(String, String)>, String>> =
        std::sync::OnceLock::new();
    MAPS.get_or_init(|| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../maps/campaign");
        (0..CAMPAIGN_LEVELS)
            .map(|level| {
                let name = format!("c{level}a");
                let text = std::fs::read_to_string(root.join(format!("{name}.map")))
                    .map_err(|error| format!("{name}: {error}"))?;
                Ok((name, text))
            })
            .collect()
    })
    .as_ref()
    .map_err(|error| error.clone().into())
}

/// The campaign's levels.
const CAMPAIGN_LEVELS: u32 = 42;

/// Whether a recorded array holds a number V8 cannot keep as a small
/// integer ([`pb2_game::atom_hash::is_small_integer`]), so that it keeps
/// the array as one of doubles; an array that held one before and holds
/// only small integers now is not told apart.
fn holds_doubles(list: Option<&Value>) -> bool {
    list.and_then(Value::as_array).is_some_and(|items| {
        items.iter().any(|item| {
            crate::whole_frame::values::is_number(item)
                && number(item).is_ok_and(|value| !pb2_game::atom_hash::is_small_integer(value))
        })
    })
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
        if key == water_clips::WATER_CLIPS {
            actual.insert(key.clone(), water_clips::dump(game, before)?);
            continue;
        }
        if key == attachments::ATTACHMENTS {
            continue;
        }
        let after = expected.get(key).unwrap_or(before);
        let dumped = globals::dump_global(game, key, before, after, events)
            .map_err(|error| format!("global {key}: {error}"))?;
        actual.insert(key.clone(), dumped.unwrap_or_else(|| before.clone()));
    }
    crate::whole_frame::decors::dump_interpolated_decors(game, &mut actual);
    crate::whole_frame::subjects::dump_camera_lock(&game.state, &mut actual);
    crate::whole_frame::decors::apply_decor_frames(game, input, &mut actual)?;
    globals::dump_gravitator_decors(game, &mut actual);
    attachments::dump(game, input, events, &mut actual)?;
    share_global_object(&mut actual);
    read_nan_key(&mut actual);
    read_undefined_key(game, &mut actual);
    array_keys::dump(game, &mut actual);
    keyed_arrays::dump(game, &mut actual);
    dump_carried_aliases(game, input, &mut actual);
    filters::dump(game, expected, &mut actual);
    crate::whole_frame::trigger_sprites::dump(game, input, expected, &mut actual);
    Ok(actual)
}

/// The recorded [`variables::CARRIED_ALIASES`] after the call, where the
/// sample reads `carried_values` and a carried value holds an object.
fn dump_carried_aliases(game: &Game, input: &Map<String, Value>, actual: &mut Map<String, Value>) {
    actual.remove(variables::CARRIED_ALIASES);
    if !input.contains_key("carried_values") {
        return;
    }
    let aliases =
        variables::dump_carried_aliases(&game.state.carried_values, &game.state.level_variables);
    if aliases.as_object().is_some_and(|found| !found.is_empty()) {
        actual.insert(variables::CARRIED_ALIASES.to_owned(), aliases);
    }
}

/// The key the sampler gives a NaN number when it writes a sample, as
/// `JSON.stringify` does.
const NAN_KEY: &str = "null";

/// The global `action_loop_index`, a computed key of the trigger
/// runner.
const LOOP_INDEX: &str = "action_loop_index";

/// The NaN V8 gives the global `NaN`.
const GLOBAL_NAN: u64 = 0x7FF8_0000_0000_0000;

/// The sampler reads every object it records at each computed key its
/// function names (tools/oracle/function-samples.ts, `plan.computed`), and
/// keeps the keys the object has: where a key such as `action_loop_index`
/// is NaN, the global object has the key, its constant `NaN`. Each global
/// object takes it then; an `undefined` key reads `undefined`, which it
/// leaves out.
fn read_nan_key(actual: &mut Map<String, Value>) {
    let is_nan = actual
        .get(LOOP_INDEX)
        .filter(|value| crate::whole_frame::values::is_number(value))
        .and_then(|value| crate::whole_frame::values::number(value).ok())
        .is_some_and(f64::is_nan);
    if !is_nan {
        return;
    }
    for holder in GLOBAL_OBJECTS {
        if let Some(Value::Object(global)) = actual.get_mut(holder) {
            global.insert(
                NAN_KEY.to_owned(),
                Value::String(format!("{GLOBAL_NAN:016x}")),
            );
        }
    }
}

/// The key `"undefined"`, which the sampler reads of every object it
/// records once a key bind holds it (physics-scope.ts `ownKeysOf`): the
/// global object has the property, its constant `undefined`.
fn read_undefined_key(game: &Game, actual: &mut Map<String, Value>) {
    let start = &game.state.main_timeline.level_start;
    let is_named = start
        .trigger_to_key_binds_down
        .iter()
        .chain(&start.trigger_to_key_binds_up)
        .any(|(key, _)| *key == pb2_game::main_timeline::level_start::BindKey::Undefined);
    if !is_named {
        return;
    }
    for holder in GLOBAL_OBJECTS {
        if let Some(Value::Object(global)) = actual.get_mut(holder) {
            global.insert(
                UNDEFINED_KEY.to_owned(),
                crate::whole_frame::values::script_json(
                    pb2_game::script_value::ScriptValue::Undefined,
                ),
            );
        }
    }
}

/// The key a key bind of a name `Keyboard` lacks is stored under.
const UNDEFINED_KEY: &str = "undefined";

/// The global object's properties that are also recorded as globals are
/// the same values: `globalThis.guns` is `guns`. Each such property takes
/// the global's value after the frame. Since the whole frame's scope
/// follows the trigger runner, whose callees name `globalThis.<name>`,
/// the global object records lists such as `guns`.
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
