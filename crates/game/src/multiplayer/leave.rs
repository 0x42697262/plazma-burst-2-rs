//! Leaving a match on a client. A hosted game closes its peers first;
//! the main server receives an ordinary join request for match -1. Only
//! a successful reply releases the lobby connection.
use crate::contact::{Events, State};
use crate::multiplayer::connection::{ReplyCallback, connection_mut, send};
use crate::multiplayer::{MessageType, NetworkClock, NetworkStop, SendPart, StopKind};
use crate::site::Site;
use alloc::string::String;

/// The match and slot requested when leaving.
const NO_MATCH: f64 = -1.0;
/// Successful reply to a join request.
const SUCCESS: &str = "ok";
/// Peer teardown is announced before the connection is destroyed.
const TERMINATED: &str = "Peer-to-peer: Connection terminated";
/// The peer was closed by the page without a transport error, so its
/// disconnect reason is still `null`.
const LOST: &str =
    "<font color=\"#ff0000\">Connection with player-hosted match was lost: null</font>";
/// A peer disconnected before the first packet.
const NOT_CONNECTED: &str =
    "<font color=\"#ff0000\">Unable to connect to player-hosted match: null</font>";

/// Stop sending state, drop the hosted game, then request to leave on
/// the main server. A closed connection ignores the send.
///
/// # Errors
/// Where the peer teardown or the reliable send stops.
pub fn close_connection(
    state: &mut State,
    events: &mut Events,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    state.multiplayer.sync_paused = true;
    if state.multiplayer.pending_connection.is_some() {
        drop_peers(state, events, clock)?;
    }
    if let Some(main) = state.multiplayer.main_connection {
        let request = [
            SendPart::Number(MessageType::JoinMatch.number()),
            SendPart::Number(NO_MATCH),
            SendPart::CallbackSlot,
            SendPart::Number(NO_MATCH),
            SendPart::Text(String::new()),
            SendPart::Text(String::new()),
        ];
        send(
            state,
            main,
            true,
            &request,
            Some(ReplyCallback::LeaveMatch),
            clock,
        )?;
    }
    Ok(())
}

/// The response to the join of match -1. The server returns no host
/// information in this branch. A different join's redirection is not a
/// leave response and stops before discarding the connection.
pub(crate) fn answer(
    state: &mut State,
    events: &mut Events,
    parts: &[String],
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    if parts.first().is_some_and(|part| part == SUCCESS) {
        if !parts.get(1).is_some_and(String::is_empty) {
            return Err(NetworkStop::new(
                StopKind::Untranslated,
                Site::LeaveRedirect,
            ));
        }
        drop_peers(state, events, clock)?;
        state.multiplayer.lobby_connection = None;
    } else {
        let error = parts
            .get(1)
            .ok_or(NetworkStop::new(StopKind::Throws, Site::LeaveError))?;
        chat(state, events, error)?;
    }
    Ok(())
}

/// No host information: disconnect every peer still present, leaving
/// removal from the connection list to the next network tick. Notify
/// the main server even when there were no peers.
fn drop_peers(
    state: &mut State,
    events: &mut Events,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    for index in 0..state.multiplayer.connections.len() {
        if connection_mut(state, index)?.peer_connected.is_some() {
            chat(state, events, TERMINATED)?;
            disconnect_peer(state, events, index)?;
        }
    }
    if let Some(main) = state.multiplayer.main_connection {
        let parts = [SendPart::Number(MessageType::P2pDisconnect.number())];
        send(state, main, true, &parts, None, clock)?;
    }
    Ok(())
}

/// A client closing a peer itself, before any transport error: no
/// server-side match, no socket, and no pending leave operation.
fn disconnect_peer(
    state: &mut State,
    events: &mut Events,
    index: usize,
) -> Result<(), NetworkStop> {
    let connection = connection_mut(state, index)?;
    if connection.closed {
        return Ok(());
    }
    if connection.server_side || connection.socket.is_some() {
        return Err(NetworkStop::new(
            StopKind::Untranslated,
            Site::PeerDisconnect,
        ));
    }
    connection.closed = true;
    connection.peer_connected = None;
    let received = connection.ever_received;
    if state
        .multiplayer
        .pending_connection
        .as_ref()
        .and_then(|pending| pending.index)
        == Some(index)
    {
        let reason = if received {
            LOST
        } else {
            NOT_CONNECTED
        };
        chat(state, events, reason)?;
        state.multiplayer.pending_connection = None;
    }
    if state.multiplayer.lobby_connection == Some(index) {
        state.multiplayer.lobby_connection = None;
    }
    Ok(())
}

/// Display a connection message before continuing with the next operation.
fn chat(state: &mut State, events: &mut Events, line: &str) -> Result<(), NetworkStop> {
    crate::chat_message::chat_new_message(state, events, line)
        .ok_or(NetworkStop::new(StopKind::Callee, Site::PeerDisconnect))
}
