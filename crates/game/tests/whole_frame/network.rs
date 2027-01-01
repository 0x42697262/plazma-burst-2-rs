//! The network's state as the whole scope records it
//! (`multiplayer.network`, tools/oracle/function-samples.ts
//! `networkSnapshot`): one JSON text whose numbers are `{"bits": hex}`,
//! `undefined` `["undefined"]`, functions `["function"]`, arrays
//! `{"array": […]}`, maps `{"map": [[key, value], …]}` and plain objects
//! `{"object": [[key, value], …]}`. [`load`] fills
//! [`pb2_game::multiplayer::Multiplayer`] from it; [`dump`] writes the
//! state back in the recorded key order, the fields this crate does not
//! model as they were recorded.

use crate::whole_frame::values::ReplayResult;
use pb2_game::contact::State;
use pb2_game::multiplayer::connection::{Connection, Message, PingSample, ReplyCallback, Socket};
use pb2_game::multiplayer::{
    MessageLogEntry, MessageType, NetworkValue, Peer, PendingConnection, SendPart,
};
use pb2_game::script_value::ScriptValue;
use serde_json::{Map, Value, json};
use std::fmt::Write as _;

/// The recorded key.
pub(crate) const NETWORK: &str = "multiplayer.network";

/// The recorded `network_report_allowed`, which the sent state reads
/// (since the duel captures with rocket launchers; older captures do not record it).
const REPORT_ALLOWED: &str = "network_report_allowed";

/// A recorded number.
fn number(value: &Value) -> ReplayResult<f64> {
    let bits = value
        .get("bits")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("expected a number, got {value}"))?;
    Ok(f64::from_bits(u64::from_str_radix(bits, 16)?))
}

/// A number as recorded.
fn number_json(value: f64) -> Value {
    json!({"bits": format!("{:016x}", value.to_bits())})
}

/// A recorded value of any kind the properties hold.
fn network_value(value: &Value) -> ReplayResult<NetworkValue> {
    Ok(match value {
        Value::Null => NetworkValue::Null,
        Value::Bool(flag) => NetworkValue::Boolean(*flag),
        Value::String(text) => NetworkValue::Text(text.clone()),
        Value::Array(_) => NetworkValue::Undefined,
        Value::Object(_) => NetworkValue::Number(number(value)?),
        Value::Number(_) => return Err(format!("unexpected {value}").into()),
    })
}

/// A value as recorded.
fn network_json(value: &NetworkValue) -> Value {
    match value {
        NetworkValue::Undefined => json!(["undefined"]),
        NetworkValue::Null => Value::Null,
        NetworkValue::Boolean(flag) => json!(flag),
        NetworkValue::Number(found) => number_json(*found),
        NetworkValue::Text(text) => json!(text),
    }
}

/// A recorded field.
fn get<'data>(value: &'data Value, key: &str) -> ReplayResult<&'data Value> {
    value
        .get(key)
        .ok_or_else(|| format!("network: missing {key}").into())
}

/// A recorded message.
fn message(value: &Value) -> ReplayResult<Message> {
    Ok(Message {
        uid: number(get(value, "uid")?)?,
        data: get(value, "data")?
            .as_str()
            .ok_or("message data")?
            .to_owned(),
        time: number(get(value, "time")?)?,
    })
}

/// A message as recorded.
fn message_json(message: &Message) -> Value {
    json!({"uid": number_json(message.uid), "data": message.data, "time": number_json(message.time)})
}

/// The flag of a queued message, the first argument of its send: the
/// message is reliable.
const RELIABLE: f64 = 1.0;

/// A queued message as recorded: `[reliable, parts]`, the parts numbers
/// or texts.
fn queued_event(value: &Value) -> ReplayResult<Vec<SendPart>> {
    let entry = array(get(value, "array")?)?;
    let [flag, parts] = entry.as_slice() else {
        return Err(format!("network: a queued message is not two values: {value}").into());
    };
    if number(flag)?.to_bits() != RELIABLE.to_bits() {
        return Err(format!("network: a queued message is not reliable: {value}").into());
    }
    array(get(parts, "array")?)?
        .iter()
        .map(|part| match part {
            Value::String(text) => Ok(SendPart::Text(text.clone())),
            _ => Ok(SendPart::Number(number(part)?)),
        })
        .collect()
}

/// A queued message as the sample writes it.
fn queued_event_json(parts: &[SendPart]) -> Value {
    let parts: Vec<Value> = parts
        .iter()
        .map(|part| match part {
            SendPart::Number(value) => number_json(*value),
            SendPart::Text(text) => json!(text),
            SendPart::CallbackSlot => json!(null),
        })
        .collect();
    json!({"array": [number_json(RELIABLE), {"array": parts}]})
}

/// A recorded list.
fn array(value: &Value) -> ReplayResult<&Vec<Value>> {
    value
        .as_array()
        .ok_or_else(|| format!("expected a list, got {value}").into())
}

/// A recorded flag.
fn boolean(value: &Value) -> ReplayResult<bool> {
    value
        .as_bool()
        .ok_or_else(|| format!("expected a flag, got {value}").into())
}

/// A connection's index as recorded: a number, or `null` or
/// `["undefined"]`.
fn index(value: &Value) -> ReplayResult<Option<usize>> {
    Ok(value.as_u64().map(usize::try_from).transpose()?)
}

std::thread_local! {
    /// The data of the reliable messages the page sent before the sample
    /// being loaded (from the capture's frames), which a replay of the
    /// time between two ticks sets: a request acknowledged before the
    /// sample left the queue of messages not yet acknowledged, while its
    /// callback still waits.
    pub(crate) static SENT_REQUESTS: std::cell::RefCell<Vec<String>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The callback of a reply number waiting at the load, whose closure the
/// samples do not record: the one the game passes with the request that
/// carries the number, found among the messages not yet acknowledged,
/// else among those sent before ([`SENT_REQUESTS`]). A request to the
/// respawn queue keeps the count of maps loaded when it was made, the
/// count at the load (a capture plays one level); the state's report of
/// the local player's damage (`RELIABLE_DAMAGE_PLAYERS_VIA_EXPLOSION`
/// with the number right after its type) lets the next report go.
fn callback_of(number: f64, outgoing: &[Message], load_count: f64) -> ReplayResult<ReplyCallback> {
    let wanted = pb2_game::multiplayer::codec::encode_number(number, false);
    let sent: Vec<String> = SENT_REQUESTS.with(|requests| requests.borrow().clone());
    let datas = outgoing
        .iter()
        .map(|found| found.data.as_str())
        .chain(sent.iter().map(String::as_str));
    for data in datas {
        let fields: Vec<&str> = data.split('\u{2}').collect();
        let kind = pb2_game::multiplayer::codec::decode_number(
            fields.first().copied().unwrap_or_default(),
        );
        let carries = fields.iter().skip(1).any(|field| *field == wanted);
        if carries && kind.to_bits() == MessageType::EnterRespawnQueue.number().to_bits() {
            return Ok(ReplyCallback::RespawnQueue { load_count });
        }
        let is_leave = kind.to_bits() == MessageType::JoinMatch.number().to_bits()
            && fields.get(1) == Some(&"-1")
            && fields.get(2) == Some(&wanted.as_str());
        if is_leave {
            return Ok(ReplyCallback::LeaveMatch);
        }
        let is_report = fields.get(1).is_some_and(|field| *field == wanted)
            && kind.to_bits() == MessageType::DamagePlayersViaExplosion.number().to_bits();
        if is_report {
            return Ok(ReplyCallback::NetworkReport);
        }
    }
    Err(format!("network: no request waits for the reply {number}").into())
}

/// Load the recorded network into `state` ([`callback_of`] gives the
/// waiting callbacks), the log with as many entries as it had (only its
/// length is recorded).
pub(crate) fn load(state: &mut State, load_count: f64, recorded: &Value) -> ReplayResult<()> {
    let text = recorded.as_str().ok_or("network: not a text")?;
    let value: Value = serde_json::from_str(text)?;
    let multiplayer = &mut state.multiplayer;
    let mut connections = Vec::new();
    for item in array(get(&value, "connections")?)? {
        let outgoing: Vec<Message> = array(get(item, "outgoing")?)?
            .iter()
            .map(message)
            .collect::<ReplayResult<_>>()?;
        let callbacks = array(get(item, "callbacks")?)?
            .iter()
            .map(|key| {
                let key = number(key)?;
                Ok((key, callback_of(key, &outgoing, load_count)?))
            })
            .collect::<ReplayResult<Vec<_>>>()?;
        let socket = if boolean(get(item, "socket")?)? {
            Some(Socket {
                connected: boolean(get(item, "socket_connected")?)?,
            })
        } else {
            None
        };
        let peer_connected = get(item, "peer_connected")?.as_bool();
        connections.push(Connection {
            serial: number(get(item, "serial")?)?,
            closed: boolean(get(item, "closed")?)?,
            server_side: boolean(get(item, "server_side")?)?,
            socket,
            peer_connected,
            outgoing,
            unreliable_out: get(item, "unreliable_out")?
                .as_str()
                .ok_or("unreliable_out")?
                .to_owned(),
            last_sent: number(get(item, "last_sent")?)?,
            has_sent: boolean(get(item, "has_sent")?)?,
            last_handled: number(get(item, "last_handled")?)?,
            must_answer: boolean(get(item, "must_answer")?)?,
            acknowledged: number(get(item, "acknowledged")?)?,
            last_packed: number(get(item, "last_packed")?)?,
            resend_after: number(get(item, "resend_after")?)?,
            received: array(get(item, "received")?)?
                .iter()
                .map(|pair| {
                    let pair = array(pair)?;
                    let key = number(pair.first().ok_or("received key")?)?;
                    Ok((key, message(pair.get(1).ok_or("received message")?)?))
                })
                .collect::<ReplayResult<_>>()?,
            next_callback: number(get(item, "next_callback")?)?,
            callbacks,
            incoming: array(get(item, "incoming")?)?
                .iter()
                .map(message)
                .collect::<ReplayResult<_>>()?,
            unreliable_in: get(item, "unreliable_in")?
                .as_str()
                .ok_or("unreliable_in")?
                .to_owned(),
            ever_received: boolean(get(item, "ever_received")?)?,
            last_send: number(get(item, "last_send")?)?,
            send_budget: number(get(item, "send_budget")?)?,
            budget_time: number(get(item, "budget_time")?)?,
            ping_samples: array(get(item, "ping_samples")?)?
                .iter()
                .map(|sample| {
                    Ok(PingSample {
                        value: number(get(sample, "value")?)?,
                        time: number(get(sample, "time")?)?,
                    })
                })
                .collect::<ReplayResult<_>>()?,
            ping: number(get(item, "ping")?)?,
        });
    }
    multiplayer.connections = connections;
    multiplayer.lobby_connection = index(get(&value, "lobby")?)?;
    multiplayer.main_connection = index(get(&value, "main")?)?;
    let hosted = index(get(&value, "hosted")?)?;
    if let Some(hosted_index) = hosted {
        let ping = multiplayer
            .connections
            .get(hosted_index)
            .map_or(f64::NAN, |connection| connection.ping);
        let peer = multiplayer
            .connections
            .get(hosted_index)
            .and_then(|connection| connection.peer_connected)
            .map(|connected| Peer {
                connected: ScriptValue::Boolean(connected),
                connecting: ScriptValue::Undefined,
            });
        match &mut multiplayer.pending_connection {
            Some(pending) => {
                pending.index = Some(hosted_index);
                pending.ping = ping;
            }
            None => {
                multiplayer.pending_connection = Some(PendingConnection {
                    index: Some(hosted_index),
                    peer,
                    ping,
                });
            }
        }
    } else if let Some(pending) = &mut multiplayer.pending_connection {
        pending.index = None;
    }
    multiplayer.is_server = boolean(get(&value, "server")?)?;
    let properties = get(&value, "sent_properties")?;
    multiplayer.sent_properties = match properties.get("array") {
        Some(list) => array(list)?
            .iter()
            .map(|entry| {
                if *entry == json!(["hole"]) {
                    return Ok(None);
                }
                network_value(entry).map(Some)
            })
            .collect::<ReplayResult<_>>()?,
        None if properties.is_null() => Vec::new(),
        None => return Err("network: sent properties are not a list".into()),
    };
    let queued = get(get(&value, "queued_events")?, "array")?;
    multiplayer.queued_events = array(queued)?
        .iter()
        .map(queued_event)
        .collect::<ReplayResult<_>>()?;
    multiplayer.bot_owners_after = number(get(&value, "bot_owners_after")?)?;
    multiplayer.sync_clock_base = number(get(&value, "sync_clock_base")?)?;
    multiplayer.sync_paused = boolean(get(&value, "sync_paused")?)?;
    multiplayer.bytes_received = number(get(&value, "bytes_received")?)?;
    multiplayer.bytes_sent = number(get(&value, "bytes_sent")?)?;
    let log_length = number(get(&value, "message_log")?)?;
    multiplayer.message_log = (0..usize::try_from(pb2_js_number::to_int32(log_length))?)
        .map(|_| MessageLogEntry {
            received: false,
            kind: f64::NAN,
            parts: Vec::new(),
            time: f64::NAN,
            is_hosted: false,
            details: Vec::new(),
        })
        .collect();
    state.hud_layer_chat_shown = get(&value, "hud_layer_chat")?.as_bool();
    state.hud_layer_bars_shown = get(&value, "hud_layer_bars")?.as_bool();
    if let Some(found) = value.get(REPORT_ALLOWED) {
        state.main_timeline.level_start.network_report_allowed = boolean(found)?;
    }
    if !array(get(&value, "queued_messages")?)?.is_empty() {
        return Err("network: queued messages at the load".into());
    }
    Ok(())
}

/// An object written in the given key order.
fn ordered(fields: &[(&str, Value)]) -> String {
    let mut written = String::from("{");
    for (position, (key, value)) in fields.iter().enumerate() {
        if position > 0 {
            written.push(',');
        }
        let _ = write!(
            written,
            "{}:{}",
            serde_json::to_string(key).unwrap_or_default(),
            compact(value)
        );
    }
    written.push('}');
    written
}

/// A value as `JSON.stringify` writes it, objects of one key or of the
/// message and sample shapes in their recorded order.
fn compact(value: &Value) -> String {
    match value {
        Value::Object(fields) => {
            let order = if fields.contains_key("value") {
                ["value", "time", "", ""]
            } else {
                ["uid", "data", "time", ""]
            };
            let mut keys: Vec<&String> = fields.keys().collect();
            keys.sort_by_key(|key| {
                order
                    .iter()
                    .position(|each| each == key)
                    .unwrap_or(usize::MAX)
            });
            let mut written = String::from("{");
            for (position, key) in keys.iter().enumerate() {
                if position > 0 {
                    written.push(',');
                }
                let _ = write!(
                    written,
                    "{}:{}",
                    serde_json::to_string(key).unwrap_or_default(),
                    compact(fields.get(*key).unwrap_or(&Value::Null))
                );
            }
            written.push('}');
            written
        }
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(compact).collect();
            format!("[{}]", parts.join(","))
        }
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// The connection's index as recorded.
fn index_json(found: Option<usize>, recorded: &Value) -> Value {
    match found {
        Some(at) => json!(at),
        None if recorded.is_null() => Value::Null,
        None => recorded.clone(),
    }
}

/// The network of `state` as recorded, the unmodeled fields taken from
/// `before` (the record it was loaded from).
pub(crate) fn dump(state: &State, before: &Value) -> ReplayResult<Value> {
    let text = before.as_str().ok_or("network: not a text")?;
    let recorded: Value = serde_json::from_str(text)?;
    let multiplayer = &state.multiplayer;
    let recorded_connections = array(get(&recorded, "connections")?)?;
    let mut connections = Vec::new();
    for (position, connection) in multiplayer.connections.iter().enumerate() {
        let empty = Value::Object(Map::new());
        let kept = recorded_connections.get(position).unwrap_or(&empty);
        let keep = |key: &str| kept.get(key).cloned().unwrap_or(Value::Null);
        let fields = [
            ("serial", number_json(connection.serial)),
            ("closed", json!(connection.closed)),
            ("server_side", json!(connection.server_side)),
            ("peer", json!(connection.peer_connected.is_some())),
            ("peer_connected", json!(connection.peer_connected)),
            ("socket", json!(connection.socket.is_some())),
            (
                "socket_connected",
                json!(connection.socket.map(|socket| socket.connected)),
            ),
            (
                "outgoing",
                Value::Array(connection.outgoing.iter().map(message_json).collect()),
            ),
            ("unreliable_out", json!(connection.unreliable_out)),
            ("last_sent", number_json(connection.last_sent)),
            ("has_sent", json!(connection.has_sent)),
            ("last_handled", number_json(connection.last_handled)),
            ("must_answer", json!(connection.must_answer)),
            ("acknowledged", number_json(connection.acknowledged)),
            ("last_packed", number_json(connection.last_packed)),
            ("resend_after", number_json(connection.resend_after)),
            (
                "received",
                Value::Array(
                    connection
                        .received
                        .iter()
                        .map(|(key, found)| json!([number_json(*key), message_json(found)]))
                        .collect(),
                ),
            ),
            ("next_callback", number_json(connection.next_callback)),
            (
                "callbacks",
                Value::Array(
                    connection
                        .callbacks
                        .iter()
                        .map(|(key, _)| number_json(*key))
                        .collect(),
                ),
            ),
            (
                "incoming",
                Value::Array(connection.incoming.iter().map(message_json).collect()),
            ),
            ("unreliable_in", json!(connection.unreliable_in)),
            ("ever_received", json!(connection.ever_received)),
            ("last_send", number_json(connection.last_send)),
            ("send_budget", number_json(connection.send_budget)),
            ("budget_time", number_json(connection.budget_time)),
            (
                "ping_samples",
                Value::Array(
                    connection
                        .ping_samples
                        .iter()
                        .map(|sample| {
                            json!({"value": number_json(sample.value), "time": number_json(sample.time)})
                        })
                        .collect(),
                ),
            ),
            ("ping", number_json(connection.ping)),
            ("ping_request_after", keep("ping_request_after")),
            ("on_receive", keep("on_receive")),
            ("user", keep("user")),
            ("match", keep("match")),
            ("slot", keep("slot")),
            ("server_state", keep("server_state")),
            ("closing", keep("closing")),
        ];
        connections.push(ordered(&fields));
    }
    let keep = |key: &str| recorded.get(key).cloned().unwrap_or(Value::Null);
    let connections_text = format!("[{}]", connections.join(","));
    let mut top = vec![
        (
            "lobby",
            index_json(multiplayer.lobby_connection, &keep("lobby")),
        ),
        (
            "main",
            index_json(multiplayer.main_connection, &keep("main")),
        ),
        (
            "hosted",
            index_json(
                multiplayer
                    .pending_connection
                    .as_ref()
                    .and_then(|pending| pending.index),
                &keep("hosted"),
            ),
        ),
        ("server", json!(multiplayer.is_server)),
        (
            "sent_properties",
            sent_properties_json(&multiplayer.sent_properties, &keep("sent_properties")),
        ),
        (
            "queued_events",
            json!({"array": multiplayer.queued_events.iter().map(|parts| queued_event_json(parts)).collect::<Vec<_>>()}),
        ),
        (
            "bot_owners_after",
            number_json(multiplayer.bot_owners_after),
        ),
        ("sync_clock_base", number_json(multiplayer.sync_clock_base)),
        ("sync_paused", json!(multiplayer.sync_paused)),
        ("bytes_received", number_json(multiplayer.bytes_received)),
        ("bytes_sent", number_json(multiplayer.bytes_sent)),
        (
            "message_log",
            number_json(f64::from(u32::try_from(multiplayer.message_log.len())?)),
        ),
        (
            "queued_messages",
            Value::Array(
                multiplayer
                    .queued_messages
                    .iter()
                    .map(|(found, owner)| json!([message_json(found), owner]))
                    .collect(),
            ),
        ),
        ("connection_due", keep("connection_due")),
        ("performance_now", keep("performance_now")),
        ("hud_layer_chat", json!(state.hud_layer_chat_shown)),
        ("hud_layer_bars", json!(state.hud_layer_bars_shown)),
    ];
    if recorded.get(REPORT_ALLOWED).is_some() {
        top.push((
            REPORT_ALLOWED,
            json!(state.main_timeline.level_start.network_report_allowed),
        ));
    }
    let rest = ordered(&top);
    let written = format!(
        "{{\"connections\":{connections_text},{}",
        rest.strip_prefix('{').unwrap_or(&rest)
    );
    Ok(json!(written))
}

/// The recorded text parsed, for a comparison field by field.
pub(crate) fn parsed(recorded: &Value) -> ReplayResult<Value> {
    let text = recorded.as_str().ok_or("network: not a text")?;
    Ok(serde_json::from_str(text)?)
}

/// `sent_properties_list`: `null` where it was declared `null` (a single
/// player page, which never sends) and the game listed nothing, else its
/// values, a hole as recorded.
fn sent_properties_json(properties: &[Option<NetworkValue>], recorded: &Value) -> Value {
    if recorded.is_null() && properties.is_empty() {
        return Value::Null;
    }
    let entries = properties
        .iter()
        .map(|entry| entry.as_ref().map_or_else(|| json!(["hole"]), network_json))
        .collect::<Vec<_>>();
    json!({ "array": entries })
}
