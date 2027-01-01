//! The multiplayer globals of the whole frame: the statics of the
//! multiplayer class the lag display reads (recorded as
//! `multiplayer.match_details` and `multiplayer.pending_connection`,
//! tools/oracle/function-samples.ts), the lag panel and the HUD layer it
//! shows, the scoreboard's rows and the stand-ins of empty slots.

use crate::whole_frame::Game;
use crate::whole_frame::values::{
    ReplayResult, field, flag, hex, is_undefined, list, number, script_json, script_value,
};
use pb2_game::lag_display::ScoreboardRow;
use pb2_game::map_load::first_pass::skin_properties::SkinValue;
use pb2_game::map_load::level::TimedEntry;
use pb2_game::multiplayer::connection::Connection;
use pb2_game::multiplayer::{MatchDetails, Peer, PendingConnection};
use pb2_game::placeholder_player::PlaceholderPlayer;
use pb2_game::script_value::ScriptValue;
use serde_json::{Map, Value, json};

/// The recorded key of the match's details.
const MATCH_DETAILS: &str = "multiplayer.match_details";

/// The recorded key of the match's details whole, one JSON text in the
/// network snapshot's encoding (tools/oracle/function-samples.ts
/// `multiplayer.match_details.whole`); captures before it record only the
/// listed keys ([`MATCH_DETAILS`]). Sorted after that key, it is loaded
/// after it.
const MATCH_DETAILS_WHOLE: &str = "multiplayer.match_details.whole";

/// A listed key's recorded value: a number as the hex of its bits, a text,
/// a boolean, `null` or `undefined`.
fn listed_value(recorded: &Value) -> ReplayResult<SkinValue> {
    Ok(match recorded {
        found if is_undefined(found) => SkinValue::Undefined,
        Value::Null => SkinValue::Null,
        Value::Bool(flag) => SkinValue::Boolean(*flag),
        found if crate::whole_frame::values::is_number(found) => SkinValue::Number(number(found)?),
        Value::String(text) => SkinValue::Text(text.clone()),
        other => return Err(format!("a match detail {other}").into()),
    })
}

/// The details of a whole record: `null`, `undefined` or the JSON text.
fn whole_details(value: &Value) -> ReplayResult<Option<MatchDetails>> {
    if value.is_null() || is_undefined(value) {
        return Ok(None);
    }
    let text = value.as_str().ok_or("match details text")?;
    let parsed: Value = serde_json::from_str(text)?;
    match whole_value(&parsed)? {
        SkinValue::Object(fields) => Ok(Some(MatchDetails { fields })),
        other => Err(format!("match details {other:?}").into()),
    }
}

/// A value of the network snapshot's encoding.
fn whole_value(value: &Value) -> ReplayResult<SkinValue> {
    if let Some(bits) = value.get("bits").and_then(Value::as_str) {
        return Ok(SkinValue::Number(f64::from_bits(u64::from_str_radix(
            bits, 16,
        )?)));
    }
    if let Some(entries) = value.get("object").and_then(Value::as_array) {
        let mut fields = Vec::new();
        for entry in entries {
            let pair = entry.as_array().ok_or("an object entry")?;
            let (Some(key), Some(child)) = (pair.first().and_then(Value::as_str), pair.get(1))
            else {
                return Err("an object entry".into());
            };
            fields.push((key.to_owned(), whole_value(child)?));
        }
        return Ok(SkinValue::Object(fields));
    }
    if let Some(elements) = value.get("array").and_then(Value::as_array) {
        return Ok(SkinValue::Array(
            elements
                .iter()
                .map(whole_value)
                .collect::<ReplayResult<_>>()?,
        ));
    }
    Ok(match value {
        Value::Null => SkinValue::Null,
        Value::Bool(flag) => SkinValue::Boolean(*flag),
        Value::String(text) => SkinValue::Text(text.clone()),
        found if is_undefined(found) => SkinValue::Undefined,
        other => return Err(format!("a whole value {other}").into()),
    })
}

/// [`whole_value`] written back.
fn whole_json(value: &SkinValue) -> Value {
    match value {
        SkinValue::Undefined => json!(["undefined"]),
        SkinValue::Null => Value::Null,
        SkinValue::Boolean(flag) => json!(flag),
        SkinValue::Number(found) => json!({"bits": format!("{:016x}", found.to_bits())}),
        SkinValue::Text(text) => json!(text),
        SkinValue::Array(elements) => {
            json!({"array": elements.iter().map(whole_json).collect::<Vec<_>>()})
        }
        SkinValue::Object(fields) => json!({
            "object": fields
                .iter()
                .map(|(key, child)| json!([key, whole_json(child)]))
                .collect::<Vec<_>>()
        }),
    }
}

/// [`listed_value`] written back.
fn listed_json(value: &SkinValue) -> Value {
    match value {
        SkinValue::Undefined => json!(["undefined"]),
        SkinValue::Null => Value::Null,
        SkinValue::Boolean(flag) => json!(flag),
        SkinValue::Number(found) => hex(*found),
        SkinValue::Text(text) => json!(text),
        SkinValue::Array(_) | SkinValue::Object(_) => json!(["object"]),
    }
}

/// The match's details after the frame where the sample records them: the
/// listed keys the record holds, each as the details hold it.
fn dump_listed_details(state: &pb2_game::contact::State, before: &Value) -> Value {
    let (Some(details), Some(recorded)) = (&state.multiplayer.match_details, before.as_object())
    else {
        return before.clone();
    };
    let mut fields = recorded.clone();
    for (key, value) in &mut fields {
        *value = listed_json(details.get(key));
    }
    Value::Object(fields)
}

/// The recorded key of the co-op timer of a multiplayer HUD and the two
/// locals of its update, one JSON text (tools/oracle/function-samples.ts
/// `hud.coop_timer`).
const COOP_TIMER: &str = "hud.coop_timer";

/// Load the co-op timer, where the sample records it.
fn load_coop_timer(state: &mut pb2_game::contact::State, value: &Value) -> ReplayResult<()> {
    let Some(text) = value.as_str() else {
        return Ok(());
    };
    let parsed: Value = serde_json::from_str(text)?;
    let timer = if flag(field(&parsed, "exists")?)? {
        Some(pb2_game::frame_close::CoopTimer {
            has_parent: flag(field(&parsed, "parent")?)?,
            visible: flag(field(&parsed, "visible")?)?,
            text: field(&parsed, "text")?
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            color: field(&parsed, "color")?
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        })
    } else {
        None
    };
    let close = &mut state.frame_close;
    close.coop_timer = timer;
    close.coop_timer_seconds = whole_value(field(&parsed, "seconds")?)?.to_number();
    close.coop_timer_state = whole_value(field(&parsed, "state")?)?;
    Ok(())
}

/// The recorded key of the multiplayer HUD's team buttons, the widest
/// caption they measured and whether they were last shown, one JSON text
/// (tools/oracle/function-samples.ts `hud.team_buttons`). The buttons of
/// the blue and red teams the second reduced mode keeps are not recorded.
const TEAM_BUTTONS: &str = "hud.team_buttons";

/// Load the team buttons, where the sample records them.
fn load_team_buttons(state: &mut pb2_game::contact::State, value: &Value) -> ReplayResult<()> {
    let Some(text) = value.as_str() else {
        return Ok(());
    };
    let parsed: Value = serde_json::from_str(text)?;
    let close = &mut state.frame_close;
    close.widest_team_caption = whole_value(field(&parsed, "widest")?)?.to_number();
    close.team_buttons_shown = match field(&parsed, "shown")? {
        Value::Bool(shown) => Some(*shown),
        _ => None,
    };
    close.team_buttons = match field(&parsed, "buttons")?.as_array() {
        Some(buttons) => buttons
            .iter()
            .map(
                |button| -> ReplayResult<pb2_game::frame_close::TeamButton> {
                    let text = |key: &str| -> ReplayResult<String> {
                        Ok(field(button, key)?.as_str().unwrap_or_default().to_owned())
                    };
                    let score = text("score")?;
                    let score = if score.is_empty() {
                        SkinValue::Number(0.0)
                    } else {
                        SkinValue::Text(score)
                    };
                    Ok(pb2_game::frame_close::TeamButton {
                        team: whole_value(field(button, "team")?)?.to_number(),
                        caption: text("caption")?,
                        caption_width: whole_value(field(button, "width")?)?.to_number(),
                        color: text("color")?,
                        score,
                        frame: whole_value(field(button, "frame")?)?.to_number(),
                        visible: flag(field(button, "visible")?)?,
                        removed: flag(field(button, "removed")?)?,
                    })
                },
            )
            .collect::<ReplayResult<_>>()?,
        None => Vec::new(),
    };
    Ok(())
}

/// The team buttons after the frame, as the sample writes them: keys in
/// the page's order.
fn team_buttons_text(state: &pb2_game::contact::State) -> String {
    let close = &state.frame_close;
    let ordered = |parts: &[(&str, Value)]| -> String {
        let fields: Vec<String> = parts
            .iter()
            .map(|(key, value)| format!("{}:{value}", json!(key)))
            .collect();
        format!("{{{}}}", fields.join(","))
    };
    let buttons: Vec<String> = close
        .team_buttons
        .iter()
        .map(|button| {
            ordered(&[
                ("team", whole_json(&SkinValue::Number(button.team))),
                ("caption", json!(button.caption)),
                ("color", json!(button.color)),
                (
                    "width",
                    whole_json(&SkinValue::Number(button.caption_width)),
                ),
                (
                    "score",
                    json!(pb2_game::hud_buttons::score_text(&button.score)),
                ),
                ("frame", whole_json(&SkinValue::Number(button.frame))),
                ("visible", json!(button.visible)),
                ("removed", json!(button.removed)),
            ])
        })
        .collect();
    let shown = close
        .team_buttons_shown
        .map_or(json!(["undefined"]), |shown| json!(shown));
    format!(
        "{{\"widest\":{},\"buttons\":[{}],\"shown\":{shown}}}",
        whole_json(&SkinValue::Number(close.widest_team_caption)),
        buttons.join(",")
    )
}

/// The co-op timer after the frame, as the sample writes it: its keys in
/// the order the page's `JSON.stringify` gives them.
fn coop_timer_text(state: &pb2_game::contact::State) -> String {
    let close = &state.frame_close;
    let timer = close.coop_timer.as_ref();
    let parts = [
        ("exists", json!(timer.is_some())),
        ("parent", json!(timer.is_some_and(|found| found.has_parent))),
        (
            "visible",
            timer.map_or(Value::Null, |found| json!(found.visible)),
        ),
        ("text", timer.map_or(Value::Null, |found| json!(found.text))),
        (
            "color",
            timer.map_or(Value::Null, |found| json!(found.color)),
        ),
        (
            "seconds",
            whole_json(&SkinValue::Number(close.coop_timer_seconds)),
        ),
        ("state", whole_json(&close.coop_timer_state)),
    ];
    let fields: Vec<String> = parts
        .iter()
        .map(|(key, value)| format!("{}:{value}", json!(key)))
        .collect();
    format!("{{{}}}", fields.join(","))
}

/// The recorded key of the pending player-hosted connection.
const PENDING_CONNECTION: &str = "multiplayer.pending_connection";

/// The recorded key of the lobby connection's ping, `null` with no
/// connection.
const LOBBY_CONNECTION_PING: &str = "multiplayer.lobby_connection.ping";

/// The two HUD layers the handler of the received state shows.
const HUD_LAYER_CHAT: &str = "@hud_layer_chat";
const HUD_LAYER_BARS: &str = "@hud_layer_bars";

/// A recorded clip's `visible`, `None` for no clip.
fn layer(value: &Value) -> ReplayResult<Option<bool>> {
    if value.is_null() || is_undefined(value) {
        return Ok(None);
    }
    Ok(Some(flag(field(value, "visible")?)?))
}

/// The lag panel, its text field and the field's HTML text, which a
/// write of `text` empties (the text itself, `_text`, is not recorded).
const LAG_PANEL: &str = "@lag_panel";
const LAG_TEXT_FIELD: &str = "val";
const HTML_TEXT: &str = "_htmlText";

/// The HUD layer the lag display shows.
const HUD_LAYER_EFFECTS: &str = "@hud_layer_effects";

/// The scoreboard's rows and a row's order key.
const HERO: &str = "hero";
const ORDER: &str = "scoreboard_order";

/// The stand-ins of empty slots.
const PLACEHOLDERS: &str = "@placeholder_players";

/// The respawn points of the model `"v2"` and an entry's expiry.
const TIMED_ENTRIES: &str = "@timed_entries";
const EXPIRY: &str = "respawn_expiry";

/// The game's own timer list `timeouts`, each entry `{f, t}`.
const TIMEOUTS: &str = "@timeouts";

/// The peer of a connection, and its two flags.
const PEER: &str = "peer";
const CONNECTED: &str = "connected";
const CONNECTING: &str = "_connecting";

/// The keys of a stand-in player the build names by its own identifiers.
const STAND_IN_IDENTIFIERS: [&str; 4] = [
    pb2_game::original_names::LIST_ONLY_KEY,
    pb2_game::original_names::DEAD_KEY,
    pb2_game::original_names::IS_PLAYER_KEY,
    pb2_game::original_names::ALIVE_PING_KEY,
];

/// A recorded element of `placeholder_players`: `None` for a hole, else
/// the stand-in's properties, each key as the game names it (the readable
/// name the sample gives an identifier back to the identifier).
fn placeholder_entry(recorded: &Value) -> ReplayResult<Option<PlaceholderPlayer>> {
    if recorded.is_null() || is_undefined(recorded) {
        return Ok(None);
    }
    let fields = recorded.as_object().ok_or("a stand-in player")?;
    let mut properties = Vec::new();
    for (key, value) in fields {
        let mut original = key.clone();
        for identifier in STAND_IN_IDENTIFIERS {
            if crate::names::name_of(identifier)? == *key {
                identifier.clone_into(&mut original);
            }
        }
        properties.push((original, listed_value(value)?));
    }
    Ok(Some(PlaceholderPlayer { properties }))
}

/// [`placeholder_entry`] written back.
fn placeholder_json(entry: Option<&PlaceholderPlayer>) -> ReplayResult<Value> {
    let Some(stand_in) = entry else {
        return Ok(json!(["undefined"]));
    };
    let mut fields = Map::new();
    for (key, value) in &stand_in.properties {
        fields.insert(crate::names::name_of(key)?, listed_json(value));
    }
    Ok(Value::Object(fields))
}

/// A recorded property or `undefined` where the record lacks it.
fn property(recorded: &Value, key: &str) -> ReplayResult<ScriptValue> {
    recorded
        .get(key)
        .map_or(Ok(ScriptValue::Undefined), script_value)
}

/// Load a multiplayer global; `false` for any other key.
pub(crate) fn load_multiplayer_global(
    game: &mut Game,
    key: &str,
    value: &Value,
) -> ReplayResult<bool> {
    let state = &mut game.state;
    match key {
        MATCH_DETAILS => {
            let details = if value.is_null() || is_undefined(value) {
                None
            } else {
                let fields = value.as_object().ok_or("match details")?;
                let mut loaded = Vec::new();
                for (key, recorded) in fields {
                    loaded.push((key.clone(), listed_value(recorded)?));
                }
                Some(MatchDetails { fields: loaded })
            };
            state.multiplayer.match_details = details;
        }
        MATCH_DETAILS_WHOLE => {
            state.multiplayer.match_details = whole_details(value)?;
        }
        COOP_TIMER => load_coop_timer(state, value)?,
        TEAM_BUTTONS => load_team_buttons(state, value)?,
        VOICE_STOP_TIMES => {}
        PENDING_CONNECTION => {
            let pending = if value.is_null() || is_undefined(value) {
                None
            } else {
                let peer = match value.get(PEER) {
                    Some(recorded) if !recorded.is_null() && !is_undefined(recorded) => {
                        Some(Peer {
                            connected: property(recorded, CONNECTED)?,
                            connecting: property(recorded, CONNECTING)?,
                        })
                    }
                    Some(_) | None => None,
                };
                let existing_index = state
                    .multiplayer
                    .pending_connection
                    .as_ref()
                    .and_then(|pending| pending.index);
                Some(PendingConnection {
                    index: existing_index,
                    peer,
                    ping: property(value, "ping")?.to_number(),
                })
            };
            state.multiplayer.pending_connection = pending;
        }
        TIMEOUTS => {
            let is_empty = value.as_array().is_some_and(Vec::is_empty);
            if !is_empty {
                return Ok(false);
            }
            game.state.respawn.timeouts.clear();
        }
        LOBBY_CONNECTION_PING => {
            if value.is_null() || is_undefined(value) {
                state.multiplayer.connections.clear();
                state.multiplayer.lobby_connection = None;
            } else {
                state.multiplayer.connections = vec![Connection {
                    ping: number(value)?,
                    ..Connection::default()
                }];
                state.multiplayer.lobby_connection = Some(0);
            }
        }
        crate::whole_frame::network::NETWORK => {
            crate::whole_frame::network::load(state, game.level.load_count, value)?;
        }
        HUD_LAYER_CHAT => state.hud_layer_chat_shown = layer(value)?,
        HUD_LAYER_BARS => state.hud_layer_bars_shown = layer(value)?,
        LAG_PANEL => state.lag_panel_shown = flag(field(value, "visible")?)?,
        HUD_LAYER_EFFECTS => state.hud_layer_effects_shown = flag(field(value, "visible")?)?,
        HERO => {
            state.hero = list(value, |row| {
                Ok(ScoreboardRow {
                    order: property(row, ORDER)?,
                    alpha: number(field(row, "alpha")?)?,
                })
            })?;
        }
        PLACEHOLDERS => {
            state.main_timeline.level_start.placeholder_players = list(value, placeholder_entry)?;
        }
        TIMED_ENTRIES => {
            game.level.timed_entries = list(value, |entry| {
                Ok(TimedEntry {
                    position_horizontal: number(field(entry, "position_horizontal")?)?,
                    position_vertical: number(field(entry, "position_vertical")?)?,
                    respawn_expiry: number(field(entry, EXPIRY)?)?,
                })
            })?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// `recorded` with `visible`, and `_visible` where it holds that field,
/// set to `shown`.
fn shown(recorded: &Value, shown: bool) -> ReplayResult<Value> {
    let mut fields = recorded.as_object().ok_or("a clip")?.clone();
    fields.insert("visible".to_owned(), json!(shown));
    if fields.contains_key("_visible") {
        fields.insert("_visible".to_owned(), json!(shown));
    }
    Ok(Value::Object(fields))
}

/// A multiplayer global after the frame; `None` for any other key. The
/// statics and the stand-ins are what the frame left them, the recorded
/// values before it; the lag panel's text is the one
/// [`pb2_game::contact::Event::LagPanelText`] gave, if any.
pub(crate) fn dump_multiplayer_global(
    game: &Game,
    key: &str,
    before: &Value,
    events: &pb2_game::contact::Events,
) -> ReplayResult<Option<Value>> {
    let state = &game.state;
    Ok(Some(match key {
        MATCH_DETAILS => dump_listed_details(state, before),
        MATCH_DETAILS_WHOLE => match &state.multiplayer.match_details {
            Some(details) if before.is_string() => {
                Value::String(whole_json(&SkinValue::Object(details.fields.clone())).to_string())
            }
            Some(_) | None => before.clone(),
        },
        COOP_TIMER if before.is_string() => Value::String(coop_timer_text(state)),
        TEAM_BUTTONS if before.is_string() => Value::String(team_buttons_text(state)),
        VOICE_STOP_TIMES if before.is_string() => voice_stop_times_text(&game.level, before)?,
        PLACEHOLDERS if before.is_array() => Value::Array(
            state
                .main_timeline
                .level_start
                .placeholder_players
                .iter()
                .map(|entry| placeholder_json(entry.as_ref()))
                .collect::<ReplayResult<_>>()?,
        ),
        PENDING_CONNECTION => match state.multiplayer.connection_ping() {
            Some(ping) if state.multiplayer.pending_connection.is_some() && before.is_object() => {
                let mut fields = before.as_object().cloned().unwrap_or_default();
                fields.insert("ping".to_owned(), crate::whole_frame::values::hex(ping));
                Value::Object(fields)
            }
            Some(_) | None => before.clone(),
        },
        COOP_TIMER | TEAM_BUTTONS | VOICE_STOP_TIMES | PLACEHOLDERS => before.clone(),
        LOBBY_CONNECTION_PING => match state
            .multiplayer
            .lobby_connection
            .and_then(|index| state.multiplayer.connections.get(index))
        {
            Some(connection) => crate::whole_frame::values::hex(connection.ping),
            None => before.clone(),
        },
        crate::whole_frame::network::NETWORK => crate::whole_frame::network::dump(state, before)?,
        HUD_LAYER_CHAT | HUD_LAYER_BARS if before.is_null() || is_undefined(before) => {
            before.clone()
        }
        HUD_LAYER_CHAT => shown(before, state.hud_layer_chat_shown.unwrap_or(false))?,
        HUD_LAYER_BARS => shown(before, state.hud_layer_bars_shown.unwrap_or(false))?,
        TIMEOUTS if before.as_array().is_some_and(Vec::is_empty) => Value::Array(
            state
                .respawn
                .timeouts
                .iter()
                .map(|timeout| json!({"f": ["function"], "t": hex(timeout.time)}))
                .collect(),
        ),
        TIMED_ENTRIES => Value::Array(
            game.level
                .timed_entries
                .iter()
                .map(|entry| {
                    json!({
                        "position_horizontal": hex(entry.position_horizontal),
                        "position_vertical": hex(entry.position_vertical),
                        (EXPIRY): hex(entry.respawn_expiry),
                    })
                })
                .collect(),
        ),
        LAG_PANEL => {
            let mut panel = shown(before, state.lag_panel_shown)?;
            let is_written = events
                .0
                .iter()
                .any(|event| matches!(event, pb2_game::contact::Event::LagPanelText(_)));
            let text_field = panel
                .as_object_mut()
                .and_then(|fields| fields.get_mut(LAG_TEXT_FIELD))
                .and_then(Value::as_object_mut);
            if let Some(text_field) = text_field
                && is_written
                && text_field.contains_key(HTML_TEXT)
            {
                text_field.insert(HTML_TEXT.to_owned(), Value::Null);
            }
            panel
        }
        HUD_LAYER_EFFECTS => shown(before, state.hud_layer_effects_shown)?,
        HERO => {
            let recorded = before.as_array().ok_or("hero")?;
            let mut rows = Vec::new();
            for (row, clip) in state.hero.iter().zip(recorded) {
                let mut fields = clip.as_object().ok_or("a row")?.clone();
                fields.insert("alpha".to_owned(), hex(row.alpha));
                if row.order != ScriptValue::Undefined {
                    fields.insert(ORDER.to_owned(), script_json(row.order));
                }
                rows.push(Value::Object(fields));
            }
            Value::Array(rows)
        }
        _ => return Ok(None),
    }))
}

/// A capture that records the match's details by their listed keys only
/// lacks `coop_state`, which the getter `mp_gamestate` reads: the recorded
/// `mp_gamestate` gives it.
/// The recorded key of each character's `stop_voice` closure time, one
/// JSON text of a list by character (tools/oracle/function-samples.ts
/// `characters.voice_stop_time`).
const VOICE_STOP_TIMES: &str = "characters.voice_stop_time";

/// Each character's time of its last sent state, where the sample
/// records it: after the characters' records are loaded (`mens`).
pub(crate) fn load_voice_stop_times(
    level: &mut pb2_game::map_load::level::Level,
    input: &serde_json::Map<String, Value>,
) -> ReplayResult<()> {
    let Some(text) = input.get(VOICE_STOP_TIMES).and_then(Value::as_str) else {
        return Ok(());
    };
    let parsed: Value = serde_json::from_str(text)?;
    for (position, recorded) in parsed
        .as_array()
        .ok_or("voice stop times")?
        .iter()
        .enumerate()
    {
        if recorded.is_null() {
            continue;
        }
        let record = level
            .characters
            .get_mut(position)
            .ok_or("a voice stop time of a character with no record")?;
        record.voice_stop_time = whole_value(recorded)?.to_number();
    }
    Ok(())
}

/// Each character's time of its last sent state after the frame, as the
/// sample writes it: null where the recorded list has null.
fn voice_stop_times_text(
    level: &pb2_game::map_load::level::Level,
    before: &Value,
) -> ReplayResult<Value> {
    let recorded: Value = serde_json::from_str(before.as_str().ok_or("voice stop times")?)?;
    let mut values = Vec::new();
    for (position, value) in recorded
        .as_array()
        .ok_or("voice stop times")?
        .iter()
        .enumerate()
    {
        if value.is_null() {
            values.push(Value::Null);
            continue;
        }
        let record = level
            .characters
            .get(position)
            .ok_or("a voice stop time of a character with no record")?;
        values.push(whole_json(&SkinValue::Number(record.voice_stop_time)));
    }
    Ok(Value::String(Value::Array(values).to_string()))
}

pub(crate) fn seed_coop_state(
    state: &mut pb2_game::contact::State,
    input: &serde_json::Map<String, Value>,
) -> ReplayResult<()> {
    if input.contains_key(MATCH_DETAILS_WHOLE) {
        return Ok(());
    }
    let Some(recorded) = input.get("mp_gamestate") else {
        return Ok(());
    };
    let is_mp = state.mp_mode;
    if let Some(details) = state.multiplayer.match_details.as_mut()
        && is_mp
        && *details.get("coop_state") == SkinValue::Undefined
    {
        details.fields.push((
            String::from("coop_state"),
            SkinValue::Number(number(recorded)?),
        ));
    }
    Ok(())
}
