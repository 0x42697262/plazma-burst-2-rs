//! A connection of the page to a server: the reliable messages it sends
//! (numbered, kept until the server acknowledges them, sent again after a
//! while) and receives (handled once, in order), the last unreliable
//! state each side sends every frame, and the round trip measured from
//! the acknowledgements.
//!
//! A packet is the text `acknowledged ␁ unreliable ␁ uid ␁ data ␁ uid ␁
//! data …`, `␁` being [`MESSAGE_SEPARATOR`]: the last reliable message
//! the sender handled, its unreliable state, then reliable messages with
//! their numbers.
use crate::atom::World;
use crate::contact::{Events, State, js_max, js_min};
use crate::map_load::level::Level;
use crate::multiplayer::codec::{
    Escapes, FIELD_SEPARATOR, MESSAGE_SEPARATOR, encode_number, escape, unescape,
};
use crate::multiplayer::{
    MessageLogEntry, NetworkClock, NetworkStop, SendPart, StopKind, caught_error,
};
use crate::number_text::number_to_string;
use crate::script_text::parse_int;
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::js_ceil;

/// The delays between two packets of a socket and of a peer connection,
/// in milliseconds.
pub(crate) const SEND_DELAY: (f64, f64) = (16.0, 4.0);

/// The bytes a socket and a peer connection may send per millisecond.
const BUDGET_RATE: (f64, f64) = (30.0, 120.0);

/// The send budget's cap on a server and on a client.
const BUDGET_CAP: (f64, f64) = (12000.0, 3000.0);

/// The share of the waiting messages a packet carries whatever the
/// budget.
const BUDGET_MINIMUM_SHARE: f64 = 0.01;

/// A message longer than this waits longer for its acknowledgement.
const LONG_MESSAGE: usize = 1000;

/// How long an acknowledgement is waited for before the waiting messages
/// are sent again, for a long and a short message.
const RESEND_DELAY: (f64, f64) = (6000.0, 2000.0);

/// How long the round trips are averaged over, and how long received
/// numbers are remembered.
const PING_WINDOW: f64 = 3000.0;

/// How long a received message's number is remembered.
const RECEIVED_MEMORY: f64 = 30000.0;

/// The ping before any acknowledgement, and with no round trip left.
const NO_PING: f64 = 9999.0;

/// A reliable message: its number `uid`, its text `data` (the message
/// type in the base, then its fields) and `Date.now()` when it was made.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// `uid`.
    pub uid: f64,
    /// `data`.
    pub data: String,
    /// `time`.
    pub time: f64,
}

/// A measured round trip: its length and the `time` of the frame that
/// measured it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PingSample {
    /// `value`.
    pub value: f64,
    /// `time`.
    pub time: f64,
}

/// What a reply to a request runs: the closures the game passes with a
/// request.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReplyCallback {
    /// The answer of the respawn queue, with the count of maps loaded
    /// when it was asked.
    RespawnQueue {
        /// `loaded_maps_copy`.
        load_count: f64,
    },
    /// A function that does nothing (`()=>{}`).
    Nothing,
    /// The answer to a report of explosion damage: the next may be sent.
    NetworkReport,
    /// The answer to the join of match -1, which leaves the current match.
    LeaveMatch,
}

/// A socket connection's state the page reads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Socket {
    /// `connected`.
    pub connected: bool,
}

/// The fields of a connection a client reads and writes.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "One field per property of the original connection"
)]
pub struct Connection {
    /// The connection's number among the page's connections.
    pub serial: f64,
    /// It was disconnected.
    pub closed: bool,
    /// It is the server's end of a connection (always `false` in the
    /// page, which is a client).
    pub server_side: bool,
    /// Its socket, `None` for a peer connection.
    pub socket: Option<Socket>,
    /// Its peer connection's `connected`, `None` for a socket.
    pub peer_connected: Option<bool>,
    /// The reliable messages sent and not acknowledged, by number.
    pub outgoing: Vec<Message>,
    /// The unreliable state to send with the next packet.
    pub unreliable_out: String,
    /// The number of the last reliable message made.
    pub last_sent: f64,
    /// A reliable message was made.
    pub has_sent: bool,
    /// The number of the last received reliable message handled.
    pub last_handled: f64,
    /// A packet must go out to acknowledge what was handled.
    pub must_answer: bool,
    /// The last reliable message the other side acknowledged.
    pub acknowledged: f64,
    /// The last reliable message put in a packet since the last resend.
    pub last_packed: f64,
    /// The time after which the waiting messages are sent again.
    pub resend_after: f64,
    /// The received reliable messages of the last 30 seconds, by number,
    /// in the order they came (a `Map`).
    pub received: Vec<(f64, Message)>,
    /// The number of the next reply callback.
    pub next_callback: f64,
    /// The reply callbacks waiting, by number, in the order they were
    /// made (a `Map`).
    pub callbacks: Vec<(f64, ReplyCallback)>,
    /// The received reliable messages not handled yet, by number.
    pub incoming: Vec<Message>,
    /// The last received unreliable state not handled yet.
    pub unreliable_in: String,
    /// Anything was received.
    pub ever_received: bool,
    /// The time of the last packet sent.
    pub last_send: f64,
    /// The bytes that may be sent.
    pub send_budget: f64,
    /// The time the budget was last refilled.
    pub budget_time: f64,
    /// The round trips of the last three seconds.
    pub ping_samples: Vec<PingSample>,
    /// The mean round trip, in milliseconds.
    pub ping: f64,
}

impl Default for Connection {
    /// A socket connection as the constructor leaves it at time 0.
    fn default() -> Self {
        Self {
            serial: 0.0,
            closed: false,
            server_side: false,
            socket: Some(Socket::default()),
            peer_connected: None,
            outgoing: Vec::new(),
            unreliable_out: String::new(),
            last_sent: -1.0,
            has_sent: false,
            last_handled: -1.0,
            must_answer: false,
            acknowledged: -1.0,
            last_packed: -1.0,
            resend_after: 0.0,
            received: Vec::new(),
            next_callback: 100.0,
            callbacks: Vec::new(),
            incoming: Vec::new(),
            unreliable_in: String::new(),
            ever_received: false,
            last_send: 0.0,
            send_budget: 0.0,
            budget_time: 0.0,
            ping_samples: Vec::new(),
            ping: 1000.0,
        }
    }
}

/// The length of a text in UTF-16 units, as `length` counts.
#[must_use]
pub fn text_length(text: &str) -> f64 {
    let count = text.encode_utf16().count();
    u32::try_from(count).map_or(f64::MAX, f64::from)
}

/// A part as the escape writes it: a number as `String(number)`.
fn part_text(part: &SendPart) -> String {
    match part {
        SendPart::Number(number) => number_to_string(*number),
        SendPart::Text(text) => text.clone(),
        SendPart::CallbackSlot => String::new(),
    }
}

/// The connection `index` of the page's list.
///
/// # Errors
/// [`NetworkStop`] for an index the list does not have.
pub fn connection_mut(state: &mut State, index: usize) -> Result<&mut Connection, NetworkStop> {
    state
        .multiplayer
        .connections
        .get_mut(index)
        .ok_or(NetworkStop::new(StopKind::Callee, Site::ConnectionRun))
}

/// The connection's sending of a message: `unreliable` replaces the state
/// sent with the next packet; else a reliable message is numbered and
/// queued, and logged. A request with a callback (`callback`) gets the
/// callback's number in place of its [`SendPart::CallbackSlot`]. Every
/// part has its separators escaped, and a reliable message's type is
/// written in the base.
///
/// # Errors
/// Where the original throws: a callback with no place for its number.
pub fn send(
    state: &mut State,
    index: usize,
    reliable: bool,
    parts: &[SendPart],
    callback: Option<ReplyCallback>,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let is_server = state.multiplayer.is_server;
    let connection = connection_mut(state, index)?;
    if connection.closed {
        return Ok(());
    }
    let mut parts: Vec<SendPart> = parts.to_vec();
    if let Some(callback) = callback {
        let Some(slot) = parts
            .iter()
            .position(|part| matches!(part, SendPart::CallbackSlot))
        else {
            return Err(NetworkStop::new(StopKind::Throws, Site::SendCallbackSlot));
        };
        let number = connection.next_callback;
        if let Some(part) = parts.get_mut(slot) {
            *part = SendPart::Text(encode_number(number, false));
        }
        set_callback(&mut connection.callbacks, number, callback);
        connection.next_callback += 1.0;
    }
    let mut texts: Vec<String> = parts
        .iter()
        .map(|part| escape(&part_text(part), Escapes::Both))
        .collect();
    if !reliable {
        connection.unreliable_out = texts.join(&String::from(FIELD_SEPARATOR));
        return Ok(());
    }
    let mut log_entry = None;
    if !is_server {
        log_entry = Some(MessageLogEntry {
            received: false,
            kind: parse_int(texts.first().map_or("", String::as_str)),
            parts: texts.clone(),
            time: clock.date_now(),
            is_hosted: false,
            details: Vec::new(),
        });
    }
    let connection = connection_mut(state, index)?;
    connection.last_sent += 1.0;
    let uid = connection.last_sent;
    connection.has_sent = true;
    let time = clock.date_now();
    if let Some(first) = texts.first_mut() {
        *first = encode_number(crate::script_value::string_to_number(first), false);
    }
    let data = texts.join(&String::from(FIELD_SEPARATOR));
    connection.outgoing.push(Message { uid, data, time });
    if let Some(entry) = log_entry {
        state.multiplayer.message_log.push(entry);
    }
    Ok(())
}

/// `Map.prototype.set`: a new key goes last, a known one keeps its place.
#[expect(clippy::float_cmp, reason = "Map keys compare by SameValueZero")]
fn set_callback(callbacks: &mut Vec<(f64, ReplyCallback)>, number: f64, callback: ReplyCallback) {
    if let Some(entry) = callbacks.iter_mut().find(|(key, _)| *key == number) {
        entry.1 = callback;
        return;
    }
    callbacks.push((number, callback));
}

/// The connection's receiving of a packet: the bytes are counted, the
/// acknowledged number and the unreliable state are taken, and each
/// reliable message not received before is remembered and queued in
/// order of number; one received before asks for an acknowledgement.
///
/// # Quirk
/// A packet shorter than 461 characters is cut in three and joined again
/// unchanged. The callback the connection calls after a packet is never
/// set.
///
/// # Errors
/// [`NetworkStop`] for a connection the page does not have.
pub fn receive(
    state: &mut State,
    index: usize,
    packet: &str,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    state.multiplayer.bytes_received += text_length(packet);
    let connection = connection_mut(state, index)?;
    let parts: Vec<&str> = packet.split(MESSAGE_SEPARATOR).collect();
    let mut pointer = 0;
    if !connection.ever_received {
        connection.ever_received = true;
    }
    let mut next = || {
        let part = parts.get(pointer).map_or_else(
            || String::from(OUT_OF_RANGE),
            |part| unescape(part, Escapes::Messages),
        );
        if pointer < parts.len() {
            pointer += 1;
        }
        part
    };
    connection.acknowledged = parse_int(&next());
    connection.unreliable_in = next();
    connection.last_packed = connection.acknowledged;
    let count = parts.len();
    let mut messages = Vec::new();
    loop {
        let has_more = {
            let read = messages.len() * 2 + 2;
            read < count
        };
        if !has_more {
            break;
        }
        let uid = parse_int(&next());
        let time = clock.date_now();
        let data = next();
        messages.push(Message { uid, data, time });
    }
    for message in messages {
        let is_known = connection
            .received
            .iter()
            .any(|(key, _)| same_value_zero(*key, message.uid));
        if is_known {
            connection.must_answer = true;
        } else {
            connection.received.push((message.uid, message.clone()));
            connection.incoming.push(message);
            if connection.incoming.len() >= 2 {
                connection
                    .incoming
                    .sort_by(|first, second| js_compare(first.uid - second.uid));
            }
        }
    }
    Ok(())
}

/// The text a read past a packet's end gives.
const OUT_OF_RANGE: &str = "out-of-range";

/// `SameValueZero`.
#[expect(clippy::float_cmp, reason = "SameValueZero compares exactly")]
fn same_value_zero(first: f64, second: f64) -> bool {
    first == second || (first.is_nan() && second.is_nan())
}

/// The order a comparator's result gives `Array.prototype.sort`: below
/// zero first, NaN as equal.
fn js_compare(difference: f64) -> core::cmp::Ordering {
    difference
        .partial_cmp(&0.0)
        .unwrap_or(core::cmp::Ordering::Equal)
}

/// The connection's work of a frame at `time`: the waiting reliable
/// messages that come next in order are handled, then the unreliable
/// state; the acknowledged messages leave the queue and give round
/// trips, whose mean of the last three seconds is the ping; numbers
/// received more than 30 seconds ago are forgotten; then, at most every
/// 16 milliseconds (4 for a peer) while connected, the game's own state
/// is sent ([`crate::multiplayer::outgoing::send_state`]) and a packet
/// goes out when there is anything to send or acknowledge: the waiting
/// messages after the last one packed, as many as the byte budget
/// allows. `true` asks the page to disconnect it.
///
/// What a handler throws is caught and reported; on the page, which is a
/// client, the connection goes on.
///
/// # Errors
/// [`NetworkStop`] where a handler's translation stops.
///
/// # Quirk
/// The debug state recording, the slow-down switches and the packet loss
/// of the connection class are off (their statics are never set), and
/// the server's timeout of unacknowledged messages and its measurement of
/// handlers do not run in the page.
#[expect(
    clippy::too_many_lines,
    clippy::float_cmp,
    reason = "One statement per line of the original method; exact comparisons"
)]
pub fn run(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    index: usize,
    time: f64,
    clock: &mut impl NetworkClock,
) -> Result<bool, NetworkStop> {
    let is_server = state.multiplayer.is_server;
    {
        let connection = connection_mut(state, index)?;
        if connection.socket.is_none() && connection.peer_connected.is_none() {
            return Ok(true);
        }
        if connection.closed {
            return Ok(true);
        }
        if !connection.outgoing.is_empty() && is_server {
            return Err(NetworkStop::new(
                StopKind::Untranslated,
                Site::ConnectionRun,
            ));
        }
    }
    loop {
        let connection = connection_mut(state, index)?;
        let Some(first) = connection.incoming.first().cloned() else {
            break;
        };
        if first.uid < connection.last_handled + 1.0 {
            connection.incoming.remove(0);
            continue;
        }
        if first.uid != connection.last_handled + 1.0 {
            break;
        }
        let handled = crate::multiplayer::reliable::handle_message(
            state, world, level, events, &first, index, clock,
        );
        match handled {
            Ok(()) => {}
            Err(stop) if stop.kind == StopKind::Throws => {
                caught_error(state, crate::multiplayer::CaughtKind::Reliable, stop);
                let connection = connection_mut(state, index)?;
                if connection.server_side {
                    return Err(NetworkStop::new(
                        StopKind::Untranslated,
                        Site::ConnectionRun,
                    ));
                }
            }
            Err(stop) => return Err(stop),
        }
        let connection = connection_mut(state, index)?;
        if !connection.incoming.is_empty() {
            connection.incoming.remove(0);
        }
        connection.last_handled += 1.0;
        connection.must_answer = true;
        if connection.closed {
            return Ok(true);
        }
    }
    let unreliable = connection_mut(state, index)?.unreliable_in.clone();
    if !unreliable.is_empty() {
        let handled = crate::multiplayer::sync::handle_sync(
            state,
            world,
            level,
            events,
            &unreliable,
            index,
            clock,
        );
        match handled {
            Ok(()) => {}
            Err(stop) if stop.kind == StopKind::Throws => {
                caught_error(state, crate::multiplayer::CaughtKind::Unreliable, stop);
                if connection_mut(state, index)?.server_side {
                    return Err(NetworkStop::new(
                        StopKind::Untranslated,
                        Site::ConnectionRun,
                    ));
                }
            }
            Err(stop) => return Err(stop),
        }
        connection_mut(state, index)?.unreliable_in = String::new();
    }
    let connection = connection_mut(state, index)?;
    let mut acknowledged = false;
    while connection
        .outgoing
        .first()
        .is_some_and(|message| message.uid <= connection.acknowledged)
    {
        let sent = connection.outgoing.remove(0);
        let value = time - sent.time;
        connection.ping_samples.push(PingSample { value, time });
        acknowledged = true;
    }
    if acknowledged {
        let oldest = time - PING_WINDOW;
        while connection
            .ping_samples
            .first()
            .is_some_and(|sample| sample.time < oldest)
        {
            connection.ping_samples.remove(0);
        }
        let mut sum = 0.0;
        for sample in &connection.ping_samples {
            sum += sample.value;
        }
        if let Some(last) = connection.ping_samples.last() {
            if is_server {
                let count = text_length_count(connection.ping_samples.len());
                connection.ping = pb2_js_number::js_round(sum / count);
            } else {
                connection.ping = last.value;
            }
        } else {
            connection.ping = NO_PING;
        }
    }
    let forgotten = time - RECEIVED_MEMORY;
    connection.received.retain(|(_, message)| {
        message.time.partial_cmp(&forgotten) != Some(core::cmp::Ordering::Less)
    });
    let (socket_delay, peer_delay) = SEND_DELAY;
    let delay = if connection.socket.is_some() {
        socket_delay
    } else {
        peer_delay
    };
    let is_connected = connection.peer_connected == Some(true)
        || connection.socket.is_some_and(|socket| socket.connected);
    if time > connection.last_send + delay && is_connected {
        crate::multiplayer::outgoing::send_state(state, world, level, events, index, clock)?;
        let connection = connection_mut(state, index)?;
        if !connection.outgoing.is_empty()
            || !connection.unreliable_out.is_empty()
            || connection.must_answer
        {
            send_packet(state, index, time)?;
        }
    }
    Ok(false)
}

/// A count as a JavaScript number.
fn text_length_count(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::MAX, f64::from)
}

/// The packet of [`run`]: the header (the last handled number and the
/// unreliable state, which is then cleared) when there is state or an
/// acknowledgement, or before the first message; after a resend delay
/// the messages are packed again from the acknowledged one; the budget is
/// refilled by the time passed; each waiting message after the last one
/// packed goes in until the budget runs out (always the first 1% of
/// them).
fn send_packet(state: &mut State, index: usize, time: f64) -> Result<(), NetworkStop> {
    let is_server = state.multiplayer.is_server;
    let connection = connection_mut(state, index)?;
    let mut parts: Vec<String> = Vec::new();
    let header = |connection: &mut Connection, parts: &mut Vec<String>| {
        if parts.is_empty() {
            parts.push(escape(
                &number_to_string(connection.last_handled),
                Escapes::Messages,
            ));
            parts.push(escape(&connection.unreliable_out, Escapes::Messages));
            connection.unreliable_out = String::new();
            connection.must_answer = false;
        }
    };
    if !connection.unreliable_out.is_empty() || connection.must_answer {
        header(connection, &mut parts);
    }
    if time > connection.resend_after {
        connection.last_packed = connection.acknowledged;
    }
    {
        let elapsed = js_max(0.0, time - connection.budget_time);
        connection.budget_time = time;
        let (socket_rate, peer_rate) = BUDGET_RATE;
        let rate = if connection.socket.is_some() {
            socket_rate
        } else {
            peer_rate
        };
        let gain = elapsed * rate;
        let (server_cap, client_cap) = BUDGET_CAP;
        if is_server {
            connection.send_budget = js_min(connection.send_budget + gain, server_cap);
        } else {
            connection.send_budget = js_min(connection.send_budget + gain, client_cap);
        }
    }
    let count = connection.outgoing.len();
    let minimum = js_ceil(text_length_count(count) * BUDGET_MINIMUM_SHARE);
    let mut message_index = 0;
    while message_index < count {
        let Some(message) = connection.outgoing.get(message_index).cloned() else {
            break;
        };
        if message.uid <= connection.last_packed {
            break;
        }
        header(connection, &mut parts);
        parts.push(escape(&number_to_string(message.uid), Escapes::Messages));
        parts.push(escape(&message.data, Escapes::Messages));
        connection.last_packed = message.uid;
        let (long_delay, short_delay) = RESEND_DELAY;
        if message.data.encode_utf16().count() > LONG_MESSAGE {
            connection.resend_after = time + long_delay;
        } else {
            connection.resend_after = time + short_delay;
        }
        let size = text_length(&number_to_string(message.uid))
            + text_length(&message.data)
            + text_length(&String::from(MESSAGE_SEPARATOR))
            + 1.0;
        connection.send_budget -= size;
        if text_length_count(message_index) > minimum && connection.send_budget <= 0.0 {
            connection.send_budget = 0.0;
            break;
        }
        message_index += 1;
    }
    if !parts.is_empty() {
        let packet = parts.join(&String::from(MESSAGE_SEPARATOR));
        state.multiplayer.bytes_sent += text_length(&packet);
        state.multiplayer.socket_outbox.push((index, packet));
        connection_mut(state, index)?.last_send = time;
    }
    Ok(())
}
