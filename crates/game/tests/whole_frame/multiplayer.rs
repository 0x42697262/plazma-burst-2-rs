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
use pb2_game::map_load::level::TimedEntry;
use pb2_game::multiplayer::connection::Connection;
use pb2_game::multiplayer::{MatchDetails, Peer, PendingConnection};
use pb2_game::script_value::ScriptValue;
use serde_json::{Value, json};

/// The recorded key of the match's details.
const MATCH_DETAILS: &str = "multiplayer.match_details";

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
                Some(MatchDetails {
                    p2p: property(value, "p2p")?,
                    players_max: property(value, "players_max")?,
                    netcode: property(value, "netcode")?.to_number(),
                    respawn_model: value
                        .get("respawn_model")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    coop_state_rethink_after: property(value, "coop_state_rethink_after")?
                        .to_number(),
                })
            };
            state.multiplayer.match_details = details;
        }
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
                Some(PendingConnection {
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
            state.main_timeline.level_start.placeholder_players =
                list(value, |entry| Ok(!entry.is_null() && !is_undefined(entry)))?;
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
        MATCH_DETAILS | PENDING_CONNECTION | PLACEHOLDERS => before.clone(),
        LOBBY_CONNECTION_PING => match state.multiplayer.connection_ping() {
            Some(ping) if state.multiplayer.pending_connection.is_none() => {
                crate::whole_frame::values::hex(ping)
            }
            Some(_) | None => before.clone(),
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
