//! The multiplayer class: its statics that the game loop reads (the
//! details of the match the page plays, the connection to a player-hosted
//! match that is being opened), the page's connections to servers
//! ([`connection`]) and what runs them every frame ([`run_connections`]):
//! the handlers of the messages they receive ([`reliable`], [`sync`]) and
//! the state the page sends ([`outgoing`]).
pub mod codec;
pub mod connection;
pub mod first_sync;
pub mod leave;
pub mod match_update;
pub mod outgoing;
pub mod player_dies;
pub mod relayed;
pub mod reliable;
pub mod remote_body;
pub mod report;
pub mod server_messages;
pub mod sync;
pub mod teams;

use crate::atom::World;
use crate::contact::{Events, State};
use crate::map_load::first_pass::skin_properties::SkinValue;
use crate::map_load::level::Level;
use crate::multiplayer::connection::{Connection, ReplyCallback};
use crate::script_value::ScriptValue;
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;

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
    /// `connections`: the page's connections, in the order they were
    /// opened.
    pub connections: Vec<Connection>,
    /// `connection`, the connection the match is played on: its index in
    /// [`Multiplayer::connections`]; `None` for `null`, before the page
    /// connects and after it disconnects.
    pub lobby_connection: Option<usize>,
    /// The connection to the main server, its index; `None` for `null`.
    pub main_connection: Option<usize>,
    /// The class runs as a server (`false` in the page).
    pub is_server: bool,
    /// The value of each property of the local player last sent, by its
    /// place in the list of sent properties; `None` for a hole, which
    /// reads `undefined` (joining a match empties the list to holes of
    /// the properties' count, and a write past its end leaves holes
    /// before it).
    pub sent_properties: Vec<Option<NetworkValue>>,
    /// Messages the game queued to send with the next state, each the
    /// arguments of a send.
    pub queued_events: Vec<Vec<SendPart>>,
    /// The `Date.now()` after which the owners of the bots' state are
    /// chosen again.
    pub bot_owners_after: f64,
    /// The `performance.now()` the sent state's clock counts from.
    pub sync_clock_base: f64,
    /// The local state is not sent.
    pub sync_paused: bool,
    /// The characters of the packets received.
    pub bytes_received: f64,
    /// The characters of the packets sent.
    pub bytes_sent: f64,
    /// The log of the reliable messages sent and, while the game tracks
    /// them, received.
    pub message_log: Vec<MessageLogEntry>,
    /// The packets the page handed a connection's socket, oldest first,
    /// each with the connection's index: what the page sends.
    pub socket_outbox: Vec<(usize, String)>,
    /// The errors a handler threw, which the page caught and reported.
    pub caught_errors: Vec<CaughtError>,
    /// `queued_messages`: relayed messages received while the level was
    /// not shown, each with its connection's index.
    pub queued_messages: Vec<(connection::Message, usize)>,
}

/// A value the network keeps of a property: any JavaScript value a
/// property of the local player holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum NetworkValue {
    /// `undefined`.
    #[default]
    Undefined,
    /// `null`.
    Null,
    /// A boolean.
    Boolean(bool),
    /// A number.
    Number(f64),
    /// A text.
    Text(String),
}

/// A part of a message to send: a number (written as `String(number)`),
/// a text, or the place of a reply callback's number.
#[derive(Debug, Clone, PartialEq)]
pub enum SendPart {
    /// A number.
    Number(f64),
    /// A text.
    Text(String),
    /// `multiplayer.CALLBACK_UID_PLACEHOLDER`.
    CallbackSlot,
}

/// An entry of the message log: the direction, the message type as
/// `parseInt` reads it, the escaped parts and `Date.now()`.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageLogEntry {
    /// It was received, not sent.
    pub received: bool,
    /// `type`.
    pub kind: f64,
    /// `parts`.
    pub parts: Vec<String>,
    /// `time`.
    pub time: f64,
    /// `is_p2p`: received on the player-hosted match's connection.
    pub is_hosted: bool,
    /// The details a handler adds to a received message (`JSON.parse`
    /// values, texts and numbers), by key in the order written; a sent
    /// message has none.
    pub details: Vec<(String, SkinValue)>,
}

impl MessageLogEntry {
    /// `details[key]=value`: a key written before keeps its place.
    pub fn set_detail(&mut self, key: &str, value: SkinValue) {
        match self.details.iter_mut().find(|(found, _)| found == key) {
            Some((_, kept)) => *kept = value,
            None => self.details.push((String::from(key), value)),
        }
    }
}

/// Which handler threw an error the connection caught.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaughtKind {
    /// A reliable message's (`net_process_reliable`).
    Reliable,
    /// The unreliable state's (`net_process_unreliable`).
    Unreliable,
}

/// An error a handler threw and the connection caught: the page reports
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaughtError {
    /// Its handler.
    pub kind: CaughtKind,
    /// Where it was thrown.
    pub site: Site,
}

/// Why the network's work did not finish.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopKind {
    /// The original throws there.
    Throws,
    /// The translation ends there.
    Untranslated,
    /// A translated callee stopped.
    Callee,
}

/// Where and why the network's work stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetworkStop {
    /// Why.
    pub kind: StopKind,
    /// Where.
    pub site: Site,
}

impl NetworkStop {
    /// A stop of `kind` at `place`.
    #[must_use]
    pub const fn new(kind: StopKind, place: Site) -> Self {
        Self { kind, site: place }
    }
}

/// The clocks the network's code reads.
pub trait NetworkClock {
    /// `Date.now()`.
    fn date_now(&mut self) -> f64;
    /// `getTimer()`.
    fn timer(&mut self) -> f64;
    /// `performance.now()`.
    fn performance_now(&mut self) -> f64;
}

/// The clock of a send from the game's code, which reads only
/// `Date.now()`: the other clocks read it too.
#[derive(Debug)]
pub struct SendClock<'clock, Read: FnMut() -> f64>(pub &'clock mut Read);

impl<Read: FnMut() -> f64> NetworkClock for SendClock<'_, Read> {
    fn date_now(&mut self) -> f64 {
        (self.0)()
    }
    fn timer(&mut self) -> f64 {
        (self.0)()
    }
    fn performance_now(&mut self) -> f64 {
        (self.0)()
    }
}

/// A number written in the base, as a part to send.
#[must_use]
pub fn encoded(number: f64) -> SendPart {
    SendPart::Text(codec::encode_number(number, false))
}

/// The number decoder on a field that may be missing: a missing field is
/// `undefined`, whose `charAt` throws.
///
/// # Errors
/// [`NetworkStop`] of kind [`StopKind::Throws`] for a missing field.
pub fn decode_field(part: Option<&str>) -> Result<f64, NetworkStop> {
    let Some(text) = part else {
        return Err(NetworkStop::new(StopKind::Throws, Site::DecodeUndefined));
    };
    Ok(codec::decode_number(text))
}

/// `details[key]=value` of the received message being handled, which
/// the log holds (its last entry) while the game tracks it.
pub(crate) fn log_detail(state: &mut State, key: &str, value: SkinValue) {
    let is_tracked = state.track_mp_logs != 0.0 && !state.track_mp_logs.is_nan();
    if is_tracked && let Some(entry) = state.multiplayer.message_log.last_mut() {
        entry.set_detail(key, value);
    }
}

/// Record an error a handler threw.
pub(crate) fn caught_error(state: &mut State, kind: CaughtKind, stop: NetworkStop) {
    state.multiplayer.caught_errors.push(CaughtError {
        kind,
        site: stop.site,
    });
}

/// The numbers of the message types, in the order the class numbers
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageType {
    /// `RELIABLE_RESPONSE`.
    Response,
    /// `RELIABLE_EXEC_TRIGGER`.
    ExecTrigger,
    /// `RELIABLE_RESPAWN`.
    Respawn,
    /// `RELIABLE_GRENADE_THROW`.
    GrenadeThrow,
    /// `RELIABLE_HIT_PLAYER`.
    HitPlayer,
    /// `RELIABLE_DAMAGE_PLAYERS_VIA_EXPLOSION`.
    DamagePlayersViaExplosion,
    /// `RELIABLE_HEAL_PLAYER`.
    HealPlayer,
    /// `RELIABLE_PROJECTILE_CREATE`.
    ProjectileCreate,
    /// `RELIABLE_PROJECTILE_REMOVE`.
    ProjectileRemove,
    /// `RELIABLE_BARREL`.
    Barrel,
    /// `RELIABLE_THROW_GUN`.
    ThrowGun,
    /// `RELIABLE_HIT_GRENADE`.
    HitGrenade,
    /// `RELIABLE_PLAYER_DIES`.
    PlayerDies,
    /// `RELIABLE_HIT_SHIELD`.
    HitShield,
    /// `RELIABLE_CHAT`.
    Chat,
    /// `RELIABLE_CREATE_MATCH`.
    CreateMatch,
    /// `RELIABLE_AUTHENTICATE`.
    Authenticate,
    /// `RELIABLE_LIST_ME_AS_HOST`.
    ListMeAsHost,
    /// `RELIABLE_SERVICE_MESSAGE`.
    ServiceMessage,
    /// `RELIABLE_GET_MATCH_LIST`.
    GetMatchList,
    /// `RELIABLE_JOIN_MATCH`.
    JoinMatch,
    /// `RELIABLE_MATCH_JOIN_RESPONSE`.
    MatchJoinResponse,
    /// `RELIABLE_MAP_CHUNK`.
    MapChunk,
    /// `RELIABLE_CLIENT_READY_FOR_FIRST_SYNC`.
    ClientReadyForFirstSync,
    /// `RELIABLE_FIRST_SYNC_RESPONSE`.
    FirstSyncResponse,
    /// `RELIABLE_MY_PLAYER_PROPERTIES_CHANGED`.
    MyPlayerPropertiesChanged,
    /// `RELIABLE_PING`.
    Ping,
    /// `RELIABLE_REPORT_USER`.
    ReportUser,
    /// `RELIABLE_ENDORDSE_USER`.
    EndorseUser,
    /// `RELIABLE_KICK_USER`.
    KickUser,
    /// `RELIABLE_MATCH_INFO_PARTIAL_UDPATE`.
    MatchInfoPartialUpdate,
    /// `RELIABLE_PLAYER_SCORE_UPDATE`.
    PlayerScoreUpdate,
    /// `RELIABLE_PLAY_SOUND`.
    PlaySound,
    /// `RELIABLE_BAN_USER`.
    BanUser,
    /// `RELIABLE_RESSURECT`.
    Resurrect,
    /// `RELIABLE_SWORD_ATTACK`.
    SwordAttack,
    /// `RELIABLE_VAR_SYNC`.
    VarSync,
    /// `RELIABLE_FLOW_AT`.
    FlowAt,
    /// `RELIABLE_AI_STATE_SYNC`.
    AiStateSync,
    /// `RELIABLE_AI_HEALTH_SYNC`.
    AiHealthSync,
    /// `RELIABLE_P2P_REQUIRE_HOSTERS_CONNECTION_INFO_FOR_NEW_PLAYER`.
    P2pRequireHostersConnectionInfo,
    /// `RELIABLE_P2P_CLIENTS_CONNECTION_INFO_REPLY`.
    P2pClientsConnectionInfoReply,
    /// `RELIABLE_P2P_PLAYER_SLOT_CHANGED`.
    P2pPlayerSlotChanged,
    /// `RELIABLE_P2P_DISCONNECT`.
    P2pDisconnect,
    /// `RELIABLE_P2P_CHAT_ADMIN_COMMAND`.
    P2pChatAdminCommand,
    /// `RELIABLE_P2P_MAP_CHANGED`.
    P2pMapChanged,
    /// `RELIABLE_TASK`.
    Task,
    /// `RELIABLE_TASK_ASNYC`.
    TaskAsync,
    /// `RELIABLE_YOU_ARE_STILL_DEAD`.
    YouAreStillDead,
    /// `RELIABLE_ENTER_RESPAWN_QUEUE`.
    EnterRespawnQueue,
}

impl MessageType {
    /// The type's number.
    #[must_use]
    pub fn number(self) -> f64 {
        let position = Self::ALL
            .iter()
            .position(|kind| *kind == self)
            .unwrap_or_default();
        crate::atom::index_value(position).unwrap_or(f64::NAN)
    }

    /// Every type, by number.
    pub const ALL: [Self; 50] = [
        Self::Response,
        Self::ExecTrigger,
        Self::Respawn,
        Self::GrenadeThrow,
        Self::HitPlayer,
        Self::DamagePlayersViaExplosion,
        Self::HealPlayer,
        Self::ProjectileCreate,
        Self::ProjectileRemove,
        Self::Barrel,
        Self::ThrowGun,
        Self::HitGrenade,
        Self::PlayerDies,
        Self::HitShield,
        Self::Chat,
        Self::CreateMatch,
        Self::Authenticate,
        Self::ListMeAsHost,
        Self::ServiceMessage,
        Self::GetMatchList,
        Self::JoinMatch,
        Self::MatchJoinResponse,
        Self::MapChunk,
        Self::ClientReadyForFirstSync,
        Self::FirstSyncResponse,
        Self::MyPlayerPropertiesChanged,
        Self::Ping,
        Self::ReportUser,
        Self::EndorseUser,
        Self::KickUser,
        Self::MatchInfoPartialUpdate,
        Self::PlayerScoreUpdate,
        Self::PlaySound,
        Self::BanUser,
        Self::Resurrect,
        Self::SwordAttack,
        Self::VarSync,
        Self::FlowAt,
        Self::AiStateSync,
        Self::AiHealthSync,
        Self::P2pRequireHostersConnectionInfo,
        Self::P2pClientsConnectionInfoReply,
        Self::P2pPlayerSlotChanged,
        Self::P2pDisconnect,
        Self::P2pChatAdminCommand,
        Self::P2pMapChanged,
        Self::Task,
        Self::TaskAsync,
        Self::YouAreStillDead,
        Self::EnterRespawnQueue,
    ];

    /// The type of a number, `None` for a number no type has.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "The original compares types exactly")]
    pub fn of(number: f64) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|kind| kind.number() == number)
    }
}

/// The types a spectator may send (and a server accept from one).
const SPECTATOR_TYPES: [MessageType; 10] = [
    MessageType::Chat,
    MessageType::JoinMatch,
    MessageType::Response,
    MessageType::ClientReadyForFirstSync,
    MessageType::ReportUser,
    MessageType::EndorseUser,
    MessageType::KickUser,
    MessageType::BanUser,
    MessageType::P2pClientsConnectionInfoReply,
    MessageType::P2pDisconnect,
];

/// Whether a player may send messages of `kind`: any player, or a
/// spectator chat, joins, replies, the first sync's request, reports,
/// kicks, bans and the player-hosted connection's replies and
/// disconnection.
#[must_use]
#[expect(clippy::float_cmp, reason = "The original compares types exactly")]
pub fn is_allowed(kind: f64, is_spectator: bool) -> bool {
    if !is_spectator {
        return true;
    }
    SPECTATOR_TYPES
        .iter()
        .any(|allowed| allowed.number() == kind)
}

/// The types that go to the main server even while a player-hosted match
/// is joined: only chat.
#[must_use]
#[expect(clippy::float_cmp, reason = "The original compares types exactly")]
pub fn is_main_server_type(kind: f64) -> bool {
    kind == MessageType::Chat.number()
}

/// The connection the game talks to: the player-hosted match's while one
/// is open, else the lobby's.
#[must_use]
pub(crate) fn talking_connection(multiplayer: &Multiplayer) -> Option<usize> {
    if let Some(pending) = &multiplayer.pending_connection {
        return pending.index;
    }
    multiplayer.lobby_connection
}

/// Whether a received message of `kind` on connection `index` must be
/// ignored because the match is player-hosted: in a player-hosted match
/// (a pending hosted connection or `match_details.p2p`), chat arriving
/// on the hosted connection and non-chat arriving on any other
/// connection are dropped.
///
/// # Errors
/// [`NetworkStop`] of kind [`StopKind::Throws`] at `missing_details`
/// when there is no hosted connection and no match details to read
/// `p2p` from.
pub(crate) fn should_ignore_hosted_message(
    multiplayer: &Multiplayer,
    index: usize,
    kind: f64,
    missing_details: Site,
) -> Result<bool, NetworkStop> {
    let is_hosted = if multiplayer.pending_connection.is_some() {
        true
    } else {
        let Some(details) = multiplayer.match_details.as_ref() else {
            return Err(NetworkStop::new(StopKind::Throws, missing_details));
        };
        details.is_p2p()
    };
    if !is_hosted {
        return Ok(false);
    }
    let is_pending = multiplayer
        .pending_connection
        .as_ref()
        .and_then(|pending| pending.index)
        == Some(index);
    if is_pending {
        return Ok(is_main_server_type(kind));
    }
    Ok(!is_main_server_type(kind))
}

/// `Multiplayer.Event`: a reliable message to the connection the game
/// talks to (the lobby's for chat), unless a spectator may not send it.
///
/// # Errors
/// As [`connection::send`].
pub fn event(
    state: &mut State,
    parts: &[SendPart],
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    request(state, parts, None, clock)
}

/// `Multiplayer.Request`: as [`event`], with a callback the reply runs.
///
/// # Errors
/// As [`connection::send`].
pub fn request(
    state: &mut State,
    parts: &[SendPart],
    callback: Option<ReplyCallback>,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let kind = match parts.first() {
        Some(SendPart::Number(kind)) => *kind,
        Some(SendPart::Text(_) | SendPart::CallbackSlot) | None => f64::NAN,
    };
    let target = if is_main_server_type(kind) {
        state.multiplayer.lobby_connection
    } else {
        talking_connection(&state.multiplayer)
    };
    if let Some(index) = target
        && is_allowed(kind, state.mp_spectator)
    {
        connection::send(state, index, true, parts, callback, clock)?;
    }
    Ok(())
}

/// The connections' work of a frame at `time` (`Multiplayer.Tick`): the
/// anti-tamper check starts, each connection runs
/// ([`connection::run`]) and one that asks to be closed leaves the list,
/// then the protected values are stored again.
///
/// # Errors
/// Where a connection stops, or the anti-tamper checks stop.
///
/// # Incomplete
/// A connection that needs a transport disconnect, rather than removal
/// after the game already closed it, stops.
pub fn run_connections(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    time: f64,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    if !state.multiplayer.is_server {
        crate::frame::var_change_prevent_start(state, world, level)
            .ok_or(NetworkStop::new(StopKind::Callee, Site::RunConnections))?;
    }
    let mut index = 0;
    while index < state.multiplayer.connections.len() {
        if connection::run(state, world, level, events, index, time, clock)? {
            if !connection::connection_mut(state, index)?.closed {
                return Err(NetworkStop::new(
                    StopKind::Untranslated,
                    Site::RunConnections,
                ));
            }
            remove_closed(&mut state.multiplayer, index);
            continue;
        }
        index += 1;
    }
    if !state.multiplayer.is_server {
        crate::frame::var_change_prevent_end(state, world, level, events)
            .ok_or(NetworkStop::new(StopKind::Callee, Site::RunConnections))?;
    }
    Ok(())
}

/// Removing a closed connection shifts every later index, not the
/// identity of the connection a pending request or queued message uses.
fn remove_closed(multiplayer: &mut Multiplayer, index: usize) {
    multiplayer.connections.remove(index);
    let shift = |found: &mut usize| {
        if *found > index {
            *found -= 1;
        }
    };
    for found in [
        multiplayer.lobby_connection.as_mut(),
        multiplayer.main_connection.as_mut(),
        multiplayer
            .pending_connection
            .as_mut()
            .and_then(|pending| pending.index.as_mut()),
    ]
    .into_iter()
    .flatten()
    {
        shift(found);
    }
    for (_, found) in &mut multiplayer.queued_messages {
        shift(found);
    }
}

/// `match_details`, the details of the match joined: the object the
/// server sent, its own keys in order, which the server's partial updates
/// write at any path ([`crate::multiplayer::match_update`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MatchDetails {
    /// The object's own keys and values, in order.
    pub fields: Vec<(String, SkinValue)>,
}

/// The key of the match's network rules.
const NETCODE: &str = "netcode";

/// The key of whether the match is hosted by a player.
const P2P: &str = "p2p";

/// The key of the match's player slots.
const PLAYERS_MAX: &str = "players_max";

/// The key of the respawn model.
const RESPAWN_MODEL: &str = "respawn_model";

/// The key of the `Date.now()` at which the server next decides the
/// co-op state.
const COOP_STATE_RETHINK_AFTER: &str = "coop_state_rethink_after";

impl MatchDetails {
    /// `match_details[key]`: `undefined` for a key it does not have.
    #[must_use]
    pub fn get(&self, key: &str) -> &SkinValue {
        self.fields
            .iter()
            .find(|(found, _)| found == key)
            .map_or(&SkinValue::Undefined, |(_, value)| value)
    }

    /// `match_details[key]=value`: a new key goes last.
    pub fn set(&mut self, key: &str, value: SkinValue) {
        match self.fields.iter_mut().find(|(found, _)| found == key) {
            Some((_, kept)) => *kept = value,
            None => self.fields.push((String::from(key), value)),
        }
    }

    /// `p2p`: the match is hosted by a player, as a condition reads it.
    #[must_use]
    pub fn is_p2p(&self) -> bool {
        self.get(P2P).is_truthy()
    }

    /// `players_max`, the match's player slots, as a number.
    #[must_use]
    pub fn players_max(&self) -> f64 {
        self.get(PLAYERS_MAX).to_number()
    }

    /// `netcode`, the version of the match's network rules, as a
    /// comparison with a number reads it: NaN for `undefined`.
    #[must_use]
    pub fn netcode(&self) -> f64 {
        self.get(NETCODE).to_number()
    }

    /// `respawn_model==="v2"`.
    #[must_use]
    pub fn is_respawn_model_v2(&self) -> bool {
        matches!(self.get(RESPAWN_MODEL), SkinValue::Text(text) if text == RESPAWN_MODEL_V2)
    }

    /// `coop_state_rethink_after=value`.
    pub fn set_coop_state_rethink_after(&mut self, value: f64) {
        self.set(COOP_STATE_RETHINK_AFTER, SkinValue::Number(value));
    }
}

/// The respawn model with a server queue.
pub const RESPAWN_MODEL_V2: &str = "v2";

impl Multiplayer {
    /// `match_details.respawn_model==="v2"`; `None` where the original
    /// throws, the details being `null`.
    #[must_use]
    pub fn is_respawn_queued(&self) -> Option<bool> {
        let details = self.match_details.as_ref()?;
        Some(details.is_respawn_model_v2())
    }

    /// `ping` of `pending_connection||connection`, the connection the
    /// game talks to; `None` with neither.
    #[must_use]
    pub fn connection_ping(&self) -> Option<f64> {
        if let Some(pending) = &self.pending_connection {
            if let Some(index) = pending.index
                && let Some(connection) = self.connections.get(index)
            {
                return Some(connection.ping);
            }
            return Some(pending.ping);
        }
        self.lobby_connection
            .and_then(|index| self.connections.get(index))
            .map(|connection| connection.ping)
    }

    /// `match_details.netcode`; `None` where the original throws, the
    /// details being `null`.
    #[must_use]
    pub fn netcode(&self) -> Option<f64> {
        self.match_details.as_ref().map(MatchDetails::netcode)
    }
}

/// A connection being opened to a player-hosted match.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PendingConnection {
    /// Its index in [`Multiplayer::connections`], `None` when not listed
    /// there.
    pub index: Option<usize>,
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
