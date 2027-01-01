//! The game's own timer list `timeouts` with its closures: the samples
//! record each entry's function as `["function"]` and its time in
//! `@timeouts`, and since target/mp-spec-join3 name each function by the
//! place it is written and the closure variables of a respawn point
//! search (`timeouts.calls`, tools/oracle/function-samples.ts
//! `timerCalls`). With both, the list loads typed
//! ([`pb2_game::respawn::Timeout`]) and its due entries run between two
//! ticks.
use crate::whole_frame::Game;
use crate::whole_frame::values::{ReplayResult, field, hex, number};
use pb2_game::respawn::queue::{RespawnOption, RespawnSearch};
use pb2_game::respawn::{Timeout, TimeoutCall};
use serde_json::{Map, Value, json};

/// The functions and closures of the timer lists.
pub(crate) const TIMER_CALLS: &str = "timeouts.calls";

/// The timer list `timeouts`, each entry `{f, t}`.
pub(crate) const TIMEOUTS: &str = "@timeouts";

/// The kinds `timeouts.calls` names a function by.
const RESPAWN_SEARCH: &str = "respawn_search";
const SPAWN_GUNS_LATER: &str = "spawn_guns_later";
const RANKED_KILL: &str = "ranked_kill";
const GRENADE_REFILL: &str = "grenade_refill";

/// Whether the sample names its timers' functions.
pub(crate) fn has_calls(input: &Map<String, Value>) -> bool {
    input.get(TIMER_CALLS).is_some_and(Value::is_string)
}

/// A number of the network snapshot's encoding: the hex of its bits, or
/// `["undefined"]`, which the search's fields hold as NaN until written.
fn bits(value: &Value) -> ReplayResult<f64> {
    if let Some(text) = value.get("bits").and_then(Value::as_str) {
        return Ok(f64::from_bits(u64::from_str_radix(text, 16)?));
    }
    if crate::whole_frame::values::is_undefined(value) {
        return Ok(f64::NAN);
    }
    Err(format!("timer call: not a number {value}").into())
}

/// [`bits`] written back: NaN as `["undefined"]`.
fn bits_json(number: f64) -> Value {
    if number.is_nan() {
        return json!(["undefined"]);
    }
    json!({"bits": format!("{:016x}", number.to_bits())})
}

/// The fields of a kept point, in the names the oracle gives them.
const OPTION_FIELDS: [&str; 13] = [
    "x",
    "y",
    "score",
    "time",
    "hash",
    "blocked_above",
    "unsupported",
    "near_water",
    "near_harmful_water",
    "near_pusher",
    "projectile_exposure",
    "enemy_exposure",
    "near_recent",
];

/// A kept point's fields, in [`OPTION_FIELDS`]' order.
fn option_fields(option: &mut RespawnOption) -> [&mut f64; 13] {
    [
        &mut option.position_horizontal,
        &mut option.position_vertical,
        &mut option.score,
        &mut option.time,
        &mut option.hash,
        &mut option.blocked_above,
        &mut option.unsupported,
        &mut option.near_water,
        &mut option.near_harmful_water,
        &mut option.near_pusher,
        &mut option.projectile_exposure,
        &mut option.enemy_exposure,
        &mut option.near_recent,
    ]
}

/// The search of a recorded closure, with the handle `handle`.
fn search(handle: u32, locals: &Value) -> ReplayResult<RespawnSearch> {
    let mut kept = Vec::new();
    for point in field(locals, "kept")?.as_array().ok_or("kept")? {
        let mut option = RespawnOption {
            position_horizontal: f64::NAN,
            position_vertical: f64::NAN,
            score: f64::NAN,
            time: f64::NAN,
            hash: f64::NAN,
            blocked_above: f64::NAN,
            unsupported: f64::NAN,
            near_water: f64::NAN,
            near_harmful_water: f64::NAN,
            near_pusher: f64::NAN,
            projectile_exposure: f64::NAN,
            enemy_exposure: f64::NAN,
            near_recent: f64::NAN,
        };
        for (name, slot) in OPTION_FIELDS.iter().zip(option_fields(&mut option)) {
            *slot = bits(field(point, name)?)?;
        }
        kept.push(option);
    }
    let hashes = field(locals, "hashes")?
        .as_array()
        .ok_or("hashes")?
        .iter()
        .map(bits)
        .collect::<ReplayResult<_>>()?;
    Ok(RespawnSearch {
        handle,
        load_count: bits(field(locals, "load_count")?)?,
        started: locals.get("started").map_or(Ok(f64::NAN), bits)?,
        deadline: bits(field(locals, "deadline")?)?,
        columns: bits(field(locals, "columns")?)?,
        kept,
        hashes,
        scored: bits(field(locals, "scored")?)?,
        rescored: bits(field(locals, "rescored")?)?,
        dropped: bits(field(locals, "dropped")?)?,
    })
}

/// The timer lists of a sample that names their functions: `timeouts`
/// typed with its times, each search's closure a search of
/// [`pb2_game::respawn::Respawn::searches`]. The list `pause_timeouts`
/// must be empty.
pub(crate) fn load_timers(game: &mut Game, input: &Map<String, Value>) -> ReplayResult<()> {
    let text = field_of(input, TIMER_CALLS)?
        .as_str()
        .ok_or("timeouts.calls is not a text")?;
    let lists: Value = serde_json::from_str(text)?;
    let lists = lists.as_array().ok_or("timeouts.calls lists")?;
    let calls = lists
        .first()
        .and_then(Value::as_array)
        .ok_or("timeouts.calls: no timeouts")?;
    let paused = lists.get(1).and_then(Value::as_array);
    if paused.is_some_and(|entries| !entries.is_empty()) {
        return Err("timeouts.calls: pause_timeouts are not loaded".into());
    }
    let times = field_of(input, TIMEOUTS)?.as_array().ok_or("@timeouts")?;
    if times.len() != calls.len() {
        return Err("timeouts.calls and @timeouts differ in length".into());
    }
    let respawn = &mut game.state.respawn;
    respawn.timeouts.clear();
    respawn.searches.clear();
    for (call, timed) in calls.iter().zip(times) {
        let time = number(field(timed, "t")?)?;
        let kind = field(call, "kind")?.as_str();
        let call = match kind {
            Some(RESPAWN_SEARCH) => {
                let handle = respawn.next_search;
                respawn.next_search = handle.wrapping_add(1);
                respawn
                    .searches
                    .push(search(handle, field(call, "locals")?)?);
                TimeoutCall::RespawnSearch(handle)
            }
            Some(SPAWN_GUNS_LATER) => TimeoutCall::SpawnGunsLater,
            Some(RANKED_KILL) => TimeoutCall::RankedKill,
            Some(GRENADE_REFILL) => TimeoutCall::GrenadeRefill,
            _ => return Err(format!("timeouts.calls: an unknown function {call}").into()),
        };
        respawn.timeouts.push(Timeout { call, time });
    }
    Ok(())
}

/// A global of the sample's input.
fn field_of<'input>(input: &'input Map<String, Value>, key: &str) -> ReplayResult<&'input Value> {
    input
        .get(key)
        .ok_or_else(|| format!("missing {key}").into())
}

/// `@timeouts` after the time: each entry's function and time.
pub(crate) fn dump_times(game: &Game) -> Value {
    Value::Array(
        game.state
            .respawn
            .timeouts
            .iter()
            .map(|timeout| json!({"f": ["function"], "t": hex(timeout.time)}))
            .collect(),
    )
}

/// `timeouts.calls` after the time: each entry's kind and a search's
/// closure; the place each function is written and a kept point's own
/// keys are the recorded entry's at the same index (no Rust value holds
/// them), and a search's local the recorded closure does not hold (the
/// engine keeps only the locals a closure names: `started` is read
/// before the first run only) is left out.
pub(crate) fn dump_calls(game: &Game, after: &Value) -> ReplayResult<Value> {
    let recorded: Value = after
        .as_str()
        .map(serde_json::from_str)
        .transpose()?
        .unwrap_or(Value::Null);
    let recorded_calls = recorded.get(0).and_then(Value::as_array);
    let respawn = &game.state.respawn;
    let mut entries = Vec::new();
    for (index, timeout) in respawn.timeouts.iter().enumerate() {
        let seen = recorded_calls.and_then(|calls| calls.get(index));
        let place = |key: &str| {
            seen.and_then(|entry| entry.get(key))
                .cloned()
                .unwrap_or(Value::Null)
        };
        let (kind, locals) = match timeout.call {
            TimeoutCall::RespawnSearch(handle) => {
                let found = respawn
                    .searches
                    .iter()
                    .find(|search| search.handle == handle)
                    .ok_or("a timer of a search that is gone")?;
                let seen_locals = seen.and_then(|entry| entry.get("locals"));
                let seen_kept = seen_locals
                    .and_then(|locals| locals.get("kept"))
                    .and_then(Value::as_array);
                let mut locals = search_json(found, seen_kept);
                if let (Some(fields), Some(seen_fields)) = (
                    locals.as_object_mut(),
                    seen_locals.and_then(Value::as_object),
                ) {
                    fields.retain(|key, _| seen_fields.contains_key(key));
                }
                (RESPAWN_SEARCH, locals)
            }
            TimeoutCall::SpawnGunsLater => (SPAWN_GUNS_LATER, Value::Null),
            TimeoutCall::RankedKill => (RANKED_KILL, Value::Null),
            TimeoutCall::GrenadeRefill => (GRENADE_REFILL, Value::Null),
            TimeoutCall::MenuVariables(_) => ("menu_variables", Value::Null),
        };
        entries.push(
            json!({"kind": kind, "file": place("file"), "line": place("line"), "locals": locals}),
        );
    }
    let paused = recorded.get(1).cloned().unwrap_or(Value::Null);
    Ok(Value::String(json!([entries, paused]).to_string()))
}

/// A search's closure as `timeouts.calls` records it.
fn search_json(search: &RespawnSearch, seen_kept: Option<&Vec<Value>>) -> Value {
    let kept: Vec<Value> = search
        .kept
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let mut copy = *option;
            let mut point = Map::new();
            for (name, value) in OPTION_FIELDS.iter().zip(option_fields(&mut copy)) {
                point.insert((*name).to_owned(), bits_json(*value));
            }
            let keys = seen_kept
                .and_then(|points| points.get(index))
                .and_then(|seen| seen.get("keys"))
                .cloned()
                .unwrap_or(Value::Null);
            point.insert("keys".to_owned(), keys);
            Value::Object(point)
        })
        .collect();
    json!({
        "load_count": bits_json(search.load_count),
        "started": bits_json(search.started),
        "deadline": bits_json(search.deadline),
        "columns": bits_json(search.columns),
        "kept": kept,
        "hashes": search.hashes.iter().map(|hash| bits_json(*hash)).collect::<Vec<_>>(),
        "scored": bits_json(search.scored),
        "rescored": bits_json(search.rescored),
        "dropped": bits_json(search.dropped),
    })
}
