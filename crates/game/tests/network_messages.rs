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
use pb2_game::multiplayer::report::{atom_for, entry_for, key_order};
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

#[test]
fn report_keys_list_indices_ascending_then_the_rest_in_order() {
    let keys = ["7", "x", "2", "-1", "10", "1.5"];
    let order = key_order(keys.iter().copied());
    assert_eq!(order, [2, 0, 4, 1, 3, 5]);
}

#[test]
fn a_report_entry_is_made_once_with_the_respawns_of_its_first_hit() {
    let mut report = Vec::new();
    entry_for(&mut report, 3.0, 2.0).unwrap().tox += 1.5;
    let entry = entry_for(&mut report, 3.0, 9.0).unwrap();
    assert_eq!(entry.respawns, 2.0);
    assert_eq!(entry.tox, 1.5);
    assert!(entry.explosion_x.is_none());
    atom_for(entry, 0.0).unwrap().tox += 1.0;
    atom_for(entry, 0.0).unwrap().tox += 1.0;
    assert_eq!(entry.affected_atoms.len(), 1);
    assert_eq!(entry.affected_atoms[0].1.tox, 2.0);
    assert_eq!(report.len(), 1);
}

#[test]
fn a_kept_health_holds_another_players_health_until_it_runs_out() {
    use pb2_game::contact::Player;
    use pb2_game::heal::{KeptHealth, adjust_to_player_allowed_hp};
    let mut state = State::default();
    let world = World {
        mens: vec![
            Player {
                ping: 10.0,
                ..Player::default()
            },
            Player {
                ping: 20.0,
                ..Player::default()
            },
        ],
        ..World::default()
    };
    state.mp_myid = 0.0;
    state.temp_keep_dmg_belows.push(KeptHealth {
        character: 1.0,
        timer: 1000.0,
        hea: 50.0,
        min_hp: 5.0,
        dying: false,
    });
    let lasts = 1000.0 + 150.0 + 20.0 * 3.0 + 10.0 * 3.0;
    let held = adjust_to_player_allowed_hp(&mut state, &world, 1.0, 80.0, &|| lasts - 1.0);
    assert_eq!(held, Some(50.0));
    let floor = adjust_to_player_allowed_hp(&mut state, &world, 1.0, 1.0, &|| lasts - 1.0);
    assert_eq!(floor, Some(5.0));
    let free = adjust_to_player_allowed_hp(&mut state, &world, 1.0, 80.0, &|| lasts);
    assert_eq!(free, Some(80.0));
    assert!(state.temp_keep_dmg_belows.is_empty());
}

/// A client joined to a player-hosted match: connection 0 is the lobby
/// socket, connection 1 is the peer connection to the host.
fn hosted_client() -> State {
    use pb2_game::map_load::first_pass::skin_properties::SkinValue;
    use pb2_game::multiplayer::{MatchDetails, Peer, PendingConnection};
    let mut state = State::default();
    let mut details = MatchDetails::default();
    details.set("p2p", SkinValue::Boolean(true));
    details.set("players_max", SkinValue::Number(8.0));
    state.multiplayer.match_details = Some(details);
    let peer_connection = Connection {
        socket: None,
        peer_connected: Some(true),
        ping: 12.0,
        ..Connection::default()
    };
    state.multiplayer.connections = vec![Connection::default(), peer_connection];
    state.multiplayer.lobby_connection = Some(0);
    state.multiplayer.pending_connection = Some(PendingConnection {
        index: Some(1),
        peer: Some(Peer {
            connected: pb2_game::script_value::ScriptValue::Boolean(true),
            connecting: pb2_game::script_value::ScriptValue::Boolean(false),
        }),
        ping: 12.0,
    });
    state
}

#[test]
fn hosted_match_routes_chat_to_lobby_and_gameplay_to_peer() {
    use pb2_game::multiplayer::{SendPart, event};
    let mut state = hosted_client();
    event(
        &mut state,
        &[
            SendPart::Number(MessageType::Chat.number()),
            SendPart::Text("hi".to_owned()),
        ],
        &mut Still(10.0),
    )
    .unwrap();
    event(
        &mut state,
        &[
            SendPart::Number(MessageType::Respawn.number()),
            SendPart::Text("0".to_owned()),
        ],
        &mut Still(11.0),
    )
    .unwrap();
    assert_eq!(state.multiplayer.connections[0].outgoing.len(), 1);
    assert_eq!(state.multiplayer.connections[1].outgoing.len(), 1);
    assert_eq!(state.multiplayer.connection_ping(), Some(12.0));
}

#[test]
fn hosted_match_prefixes_service_messages_by_connection() {
    use pb2_game::map_load::first_pass::skin_properties::SkinValue;
    let mut state = hosted_client();
    state.track_mp_logs = 1.0;
    let mut events = Events::default();
    let from_host = Message {
        uid: 0.0,
        data: data(MessageType::ServiceMessage, &["welcome"]),
        time: 0.0,
    };
    handle_message(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &mut events,
        &from_host,
        1,
        &mut Still(10.0),
    )
    .unwrap();
    let from_lobby = Message {
        uid: 1.0,
        data: data(MessageType::ServiceMessage, &["notice"]),
        time: 0.0,
    };
    handle_message(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &mut events,
        &from_lobby,
        0,
        &mut Still(11.0),
    )
    .unwrap();
    assert_eq!(
        state.multiplayer.message_log[0].details[0].1,
        SkinValue::Text(
            "<font color=\"#333366\">[ Player-hosted server ]</font> welcome".to_owned()
        )
    );
    assert!(state.multiplayer.message_log[0].is_hosted);
    assert_eq!(
        state.multiplayer.message_log[1].details[0].1,
        SkinValue::Text("<font color=\"#3333aa\">[ Main server ]</font> notice".to_owned())
    );
    assert!(!state.multiplayer.message_log[1].is_hosted);
}

#[test]
fn hosted_match_filters_messages_by_connection_and_type() {
    use pb2_game::contact::Event;
    let mut state = hosted_client();
    let mut events = Events::default();
    let lobby_sound = Message {
        uid: 0.0,
        data: data(MessageType::PlaySound, &["beep"]),
        time: 0.0,
    };
    handle_message(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &mut events,
        &lobby_sound,
        0,
        &mut Still(10.0),
    )
    .unwrap();
    assert!(events.0.is_empty());

    let host_sound = Message {
        uid: 1.0,
        data: data(MessageType::PlaySound, &["am_wind"]),
        time: 0.0,
    };
    handle_message(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &mut events,
        &host_sound,
        1,
        &mut Still(11.0),
    )
    .unwrap();
    assert!(
        events
            .0
            .iter()
            .any(|event| matches!(event, Event::PlaySoundSourceFull(_, _)))
    );

    let host_chat = Message {
        uid: 2.0,
        data: data(MessageType::Chat, &["0", "hello"]),
        time: 0.0,
    };
    handle_message(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &mut events,
        &host_chat,
        1,
        &mut Still(12.0),
    )
    .unwrap();

    let lobby_first_sync = Message {
        uid: 3.0,
        data: data(MessageType::FirstSyncResponse, &["0", "{}", ""]),
        time: 0.0,
    };
    handle_message(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &mut events,
        &lobby_first_sync,
        0,
        &mut Still(13.0),
    )
    .unwrap();

    state.multiplayer.match_details = None;
    let short_circuit = Message {
        uid: 4.0,
        data: data(MessageType::PlaySound, &["beep"]),
        time: 0.0,
    };
    handle_message(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &mut events,
        &short_circuit,
        0,
        &mut Still(14.0),
    )
    .unwrap();

    state.multiplayer.pending_connection = None;
    let stop = handle_message(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &mut events,
        &short_circuit,
        0,
        &mut Still(15.0),
    )
    .unwrap_err();
    assert_eq!(stop.kind, StopKind::Throws);
    assert_eq!(stop.site, Site::PlaySoundMessage);
}

#[test]
fn hosted_chat_from_a_spectator_keeps_raw_and_escaped_text_separate() {
    use pb2_game::contact::Event;
    use pb2_game::main_timeline::FrameLabel;
    use pb2_game::map_load::first_pass::skin_properties::SkinValue;
    use pb2_game::placeholder_player::{NICKNAME_KEY, PlaceholderPlayer};
    let mut state = hosted_client();
    state.main_timeline_frame = FrameLabel::Gaming.frame();
    state.track_mp_logs = 1.0;
    state.mp_spectator = true;
    state.chat.display_chat = 1.0;
    state.game_mode = 1.0;
    let mut speaker = PlaceholderPlayer::new();
    speaker
        .set(NICKNAME_KEY, SkinValue::Text("<A>".into()))
        .unwrap();
    state.main_timeline.level_start.placeholder_players = vec![Some(speaker)];
    let mut events = Events::default();
    let sender = encode_number(0.0, false);
    let team = encode_number(2.0, false);
    let raw = "<hi>\n";
    let message = Message {
        uid: 0.0,
        data: data(MessageType::Chat, &[&sender, &team, raw]),
        time: 0.0,
    };
    let mut level = Level {
        user_says_trigger: -1.0,
        ..Level::default()
    };
    handle_message(
        &mut state,
        &mut World::default(),
        &mut level,
        &mut events,
        &message,
        0,
        &mut Still(0.0),
    )
    .unwrap();
    let logged = &state.multiplayer.message_log[0];
    assert_eq!(logged.parts[2], "&lt;hi&gt;");
    assert_eq!(
        logged.details.last().unwrap().1,
        SkinValue::Text(raw.into())
    );
    assert!(events.0.iter().any(|event| matches!(event, Event::ChatLineText(_, text) if text.contains("[Team Chat](Spectator) &lt;A&gt;"))));
}

/// The legacy reply sets a flag. Each frame reads the clock and throws
/// before the handler that would clear it, even in single player.
#[test]
fn a_pending_legacy_reply_throws_before_mouse_or_simulation_updates() {
    use pb2_game::frame::{FrameInput, start_frame};
    let mut state = State {
        mp_get_done_hap: true,
        mouse_x: 3.0,
        c_sim_rt: 4.0,
        ..State::default()
    };
    let input = FrameInput {
        stage_mouse: (15.0, 12.0),
    };
    let mut reads = 0;
    for multiplayer in [false, true] {
        state.mp_mode = multiplayer;
        let result = start_frame(
            &mut state,
            &World::default(),
            &Level::default(),
            &mut Events::default(),
            input,
            &mut || {
                reads += 1;
                10.0
            },
        );
        assert_eq!(result, Some(None));
        assert!(state.mp_get_done_hap);
        assert!(state.allow_unlag_fps);
        assert_eq!(state.mouse_x, 3.0);
        assert_eq!(state.c_sim_rt, 4.0);
    }
    assert_eq!(reads, 2);
}

/// The peer drops immediately; the lobby is released by the server's
/// reply, which also sends the peer disconnect notice once more.
#[test]
fn leaving_a_hosted_match_waits_for_the_main_server_reply() {
    let mut state = hosted_client();
    state.multiplayer.main_connection = Some(0);
    let mut events = Events::default();
    pb2_game::multiplayer::leave::close_connection(&mut state, &mut events, &mut Still(7.0))
        .unwrap();
    assert!(state.multiplayer.sync_paused);
    assert!(state.multiplayer.pending_connection.is_none());
    assert!(state.multiplayer.connections[1].closed);
    assert_eq!(state.multiplayer.connections[1].peer_connected, None);
    assert_eq!(state.multiplayer.lobby_connection, Some(0));
    let main = &state.multiplayer.connections[0];
    assert_eq!(main.callbacks, vec![(100.0, ReplyCallback::LeaveMatch)]);
    assert_eq!(main.outgoing[0].data, data(MessageType::P2pDisconnect, &[]));
    let id = encode_number(100.0, false);
    assert_eq!(
        main.outgoing[1].data,
        data(MessageType::JoinMatch, &["-1", &id, "-1", "", ""])
    );
    let reply = Message {
        uid: 0.0,
        time: 8.0,
        data: data(MessageType::Response, &[&id, "ok", "", "-1"]),
    };
    handle_message(
        &mut state,
        &mut World::default(),
        &mut Level::default(),
        &mut events,
        &reply,
        0,
        &mut Still(8.0),
    )
    .unwrap();
    assert_eq!(state.multiplayer.lobby_connection, None);
    assert_eq!(state.multiplayer.main_connection, Some(0));
    assert!(state.multiplayer.connections[0].callbacks.is_empty());
    assert_eq!(
        state.multiplayer.connections[0].outgoing[2].data,
        data(MessageType::P2pDisconnect, &[])
    );
}
