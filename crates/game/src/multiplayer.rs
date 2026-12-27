//! The statics of the multiplayer class that the game loop reads: the
//! details of the match the page plays and the connection to a
//! player-hosted match that is being opened.
use crate::script_value::ScriptValue;
use alloc::string::String;

/// The multiplayer class's statics the frame reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Multiplayer {
    /// `match_details`: the details of the match joined, an object the
    /// join reply gives; `None` for `null` or `undefined`, as before any
    /// join.
    pub match_details: Option<MatchDetails>,
    /// `pending_connection`: the connection to a player-hosted match
    /// being opened; `None` for `null`, as in a match on the lobby.
    pub pending_connection: Option<PendingConnection>,
    /// The lobby's connection; `None` for `null`, before the page
    /// connects and after it disconnects.
    pub lobby_connection: Option<LobbyConnection>,
}

/// The fields of the lobby's connection the game reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LobbyConnection {
    /// `ping`: the connection's round trip in milliseconds (1000 until
    /// measured).
    pub ping: f64,
}

/// The fields of `match_details` the frame reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MatchDetails {
    /// `p2p`: the match is hosted by a player.
    pub p2p: ScriptValue,
    /// `players_max`: the match's player slots.
    pub players_max: ScriptValue,
    /// `netcode`: the version of the match's network rules; NaN for
    /// `undefined`, which compares as it does.
    pub netcode: f64,
    /// `respawn_model`: `"v2"` for respawns the server queues; `None` for
    /// `undefined`.
    pub respawn_model: Option<String>,
}

/// The respawn model with a server queue.
pub const RESPAWN_MODEL_V2: &str = "v2";

impl Multiplayer {
    /// `match_details.respawn_model==="v2"`; `None` where the original
    /// throws, the details being `null`.
    #[must_use]
    pub fn is_respawn_queued(&self) -> Option<bool> {
        let details = self.match_details.as_ref()?;
        Some(details.respawn_model.as_deref() == Some(RESPAWN_MODEL_V2))
    }

    /// `ping` of `pending_connection||lobby_connection`, the connection
    /// the game talks to; `None` with neither.
    #[must_use]
    pub fn connection_ping(&self) -> Option<f64> {
        if let Some(pending) = &self.pending_connection {
            return Some(pending.ping);
        }
        self.lobby_connection
            .as_ref()
            .map(|connection| connection.ping)
    }

    /// `match_details.netcode`; `None` where the original throws, the
    /// details being `null`.
    #[must_use]
    pub fn netcode(&self) -> Option<f64> {
        self.match_details.as_ref().map(|details| details.netcode)
    }
}

/// A connection being opened to a player-hosted match.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PendingConnection {
    /// The connection's peer, `null` (`None`) for a socket connection.
    pub peer: Option<Peer>,
    /// `ping`: its round trip in milliseconds.
    pub ping: f64,
}

/// The peer of a player-hosted connection.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Peer {
    /// `connected`: the peer's channel is open.
    pub connected: ScriptValue,
    /// `_connecting`: the peer is still opening it.
    pub connecting: ScriptValue,
}
