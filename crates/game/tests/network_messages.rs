//! The page's connection to a server on hand-built states: the text forms
//! of numbers and fields, a packet received and handled in order, the
//! server's ping answered, a reply running its callback, and the throws of
//! a message read past its end. The whole network is replayed against a
//! match capture (`replay_match_network`, `tests/replay_on_enter_frame.rs`).
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "Hand-built states, compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Events, State};
use pb2_game::map_load::level::Level;
use pb2_game::multiplayer::codec::{
    Escapes, FIELD_SEPARATOR, MESSAGE_SEPARATOR, decode_number, encode_number, escape, unescape,
};
use pb2_game::multiplayer::connection::{Connection, Message, ReplyCallback, receive};
use pb2_game::multiplayer::reliable::handle_message;
use pb2_game::multiplayer::{MessageType, NetworkClock, StopKind, decode_field};
use pb2_game::site::Site;

/// A clock that stands still.
struct Still(f64);

impl NetworkClock for Still {
    fn date_now(&mut self) -> f64 {
        self.0
    }
    fn timer(&mut self) -> f64 {
        self.0
    }
    fn performance_now(&mut self) -> f64 {
        self.0
    }
}

/// A client with one socket connection, the lobby's.
fn client() -> State {
    let mut state = State::default();
    state.multiplayer.connections = vec![Connection::default()];
    state.multiplayer.lobby_connection = Some(0);
    state
}

/// The data of a message of `kind` with `fields`.
fn data(kind: MessageType, fields: &[&str]) -> String {
    let mut parts = vec![encode_number(kind.number(), false)];
    parts.extend(fields.iter().map(|field| (*field).to_owned()));
    parts.join(&FIELD_SEPARATOR.to_string())
}

#[test]
fn numbers_round_trip_through_the_base() {
    for number in [0.0, 1.0, 120.0, 121.0, -5.0, 123_456_789.0] {
        assert_eq!(decode_number(&encode_number(number, false)), number);
    }
    assert_eq!(encode_number(0.0, true), "");
    assert_eq!(encode_number(f64::NAN, false), "undefined");
    assert_eq!(encode_number(2.5, false), encode_number(3.0, false));
}

#[test]
fn a_unit_outside_the_digits_counts_as_minus_one_per_utf16_unit() {
    let one = decode_number("\u{1F600}");
    let base = 122.0;
    assert_eq!(one, -1.0 - base);
}

#[test]
fn separators_are_escaped_inside_a_field() {
    let text = format!("a{MESSAGE_SEPARATOR}b{FIELD_SEPARATOR}c");
    let escaped = escape(&text, Escapes::Both);
    assert!(!escaped.contains(MESSAGE_SEPARATOR));
    assert!(!escaped.contains(FIELD_SEPARATOR));
    assert_eq!(unescape(&escaped, Escapes::Both), text);
}

#[test]
fn a_missing_field_throws_in_the_decoder() {
    let stop = decode_field(None).unwrap_err();
    assert_eq!(stop.kind, StopKind::Throws);
    assert_eq!(stop.site, Site::DecodeUndefined);
    assert_eq!(decode_field(Some("")).unwrap(), 0.0);
}

#[test]
fn a_packet_queues_its_new_messages_in_order_and_answers_a_known_one() {
    let mut state = client();
    let separator = MESSAGE_SEPARATOR.to_string();
    let packet = ["4", "", "2", "b", "1", "a"].join(&separator);
    receive(&mut state, 0, &packet, &mut Still(7.0)).unwrap();
    let connection = &state.multiplayer.connections[0];
    assert_eq!(connection.acknowledged, 4.0);
    let uids: Vec<f64> = connection
        .incoming
        .iter()
        .map(|message| message.uid)
        .collect();
    assert_eq!(uids, [1.0, 2.0]);
    assert!(!connection.must_answer);
    let again = ["4", "", "1", "a"].join(&separator);
    receive(&mut state, 0, &again, &mut Still(8.0)).unwrap();
    let connection = &state.multiplayer.connections[0];
    assert!(connection.must_answer);
    assert_eq!(connection.incoming.len(), 2);
}

#[test]
fn the_servers_ping_is_answered_with_its_callback_number() {
    let mut state = client();
    let message = Message {
        uid: 0.0,
        data: data(MessageType::Ping, &["xy"]),
        time: 0.0,
    };
    handle_message(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &mut Events::default(),
        &message,
        0,
        &mut Still(10.0),
    )
    .unwrap();
    let sent = &state.multiplayer.connections[0].outgoing;
    assert_eq!(sent.len(), 1);
    let expected = data(MessageType::Response, &["xy"]);
    assert_eq!(sent[0].data, expected);
}

#[test]
fn a_ping_without_a_callback_number_throws() {
    let mut state = client();
    let message = Message {
        uid: 0.0,
        data: data(MessageType::Ping, &[]),
        time: 0.0,
    };
    let stop = handle_message(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &mut Events::default(),
        &message,
        0,
        &mut Still(10.0),
    )
    .unwrap_err();
    assert_eq!(stop.kind, StopKind::Throws);
}

#[test]
fn a_reply_runs_and_forgets_its_callback() {
    let mut state = client();
    state.main_timeline.level_start.network_report_allowed = false;
    state.multiplayer.connections[0]
        .callbacks
        .push((100.0, ReplyCallback::NetworkReport));
    let message = Message {
        uid: 0.0,
        data: data(MessageType::Response, &[&encode_number(100.0, false)]),
        time: 0.0,
    };
    handle_message(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &mut Events::default(),
        &message,
        0,
        &mut Still(10.0),
    )
    .unwrap();
    assert!(state.main_timeline.level_start.network_report_allowed);
    assert!(state.multiplayer.connections[0].callbacks.is_empty());
}

#[test]
fn a_reply_without_its_number_throws_in_the_decoder() {
    let mut state = client();
    let message = Message {
        uid: 0.0,
        data: data(MessageType::Response, &[]),
        time: 0.0,
    };
    let stop = handle_message(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &mut Events::default(),
        &message,
        0,
        &mut Still(10.0),
    )
    .unwrap_err();
    assert_eq!(stop.site, Site::DecodeUndefined);
}
