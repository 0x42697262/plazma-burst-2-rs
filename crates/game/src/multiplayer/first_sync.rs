//! The server's first state of a player of the match, on a client
//! (`RELIABLE_FIRST_SYNC_RESPONSE`): a connected player's character comes
//! in, takes the properties the server keeps of it (its skin through the
//! skin setter, its weapon slots through their setters) and spawns; a
//! disconnected one goes out.
use crate::atom::{World, slot};
use crate::contact::{Events, State};
use crate::level_variables::VariableValue;
use crate::map_load::first_pass::skin_properties::SkinValue;
use crate::map_load::level::Level;
use crate::multiplayer::{NetworkClock, NetworkStop, StopKind, decode_field};
use crate::placeholder_player::{
    GUI_KEY, HEALTH_KEY, IO_KEY, LOGIN_KEY, NICKNAME_KEY, PlaceholderPlayer, VISIBLE_KEY,
};
use crate::region::UseTarget;
use crate::site::Site;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// The keys the handler adds to the logged message's details.
mod details {
    /// `login`, the player's login.
    pub(super) const LOGIN: &str = "login";
    /// `nickname`, the player's name.
    pub(super) const NICKNAME: &str = "nickname";
    /// `sync_type`.
    pub(super) const SYNC_TYPE: &str = "sync_type";
    /// The login and name before they are known.
    pub(super) const UNKNOWN: &str = "?";
    /// The sync type of a connected player.
    pub(super) const CONNECTED: &str = "connected";
    /// The sync type of a disconnected player.
    pub(super) const DISCONNECTED: &str = "disconnected";
}

/// The chat lines of the handler.
mod lines {
    /// A player connects into a character that is no player.
    pub(super) const ACTOR_SLOT: &str =
        "Error: Player connects into actor slot. Converting actor into player";
    /// The start of a line about a player.
    pub(super) const START: &str = "<font color=\"#929292\">";
    /// A player is spectating.
    pub(super) const SPECTATING: &str = " is spectating</font>";
    /// A player connected.
    pub(super) const CONNECTED: &str = " connected</font>";
    /// A player stopped spectating.
    pub(super) const NO_LONGER_SPECTATING: &str = " is no longer spectating</font>";
    /// A player left.
    pub(super) const LEFT: &str = " left the game</font>";
}

/// The weapon slots a player owns, `slot0` to `slot9`
/// (`first_owned_slot` to `last_owned_slot`).
const OWNED_SLOTS: usize = 10;

/// The start of a weapon slot's property name.
const SLOT_PREFIX: &str = "slot";

/// The trigger initiator of a spectator's connection.
const NO_INITIATOR: f64 = -1.0;

/// The trigger of none.
const NO_TRIGGER: f64 = -1.0;

/// Where the handler stopped: the exception a callee recorded (the
/// original throws there), else a callee that stopped.
fn stopped(state: &mut State) -> NetworkStop {
    match crate::thrown::catch(state) {
        Some(exception) => NetworkStop::new(StopKind::Throws, exception.site),
        None => NetworkStop::new(StopKind::Callee, Site::FirstSync),
    }
}

/// A callee that found no value it needs.
const CALLEE: NetworkStop = NetworkStop::new(StopKind::Callee, Site::FirstSync);

/// A property of a player the server keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Property {
    /// `respawns`.
    Respawns,
    /// `kills`.
    Kills,
    /// `deaths`.
    Deaths,
    /// `nickname`, the name.
    Nickname,
    /// `login`.
    Login,
    /// `auth_id`.
    AuthId,
    /// `team`.
    Team,
    /// `skin_snapshot`, whose setter is the skin setter.
    SkinSnapshot,
    /// `slot<n>`, whose setter is the weapon slot's.
    Slot(usize),
    /// `curwea`, the gun in hand.
    Curwea,
    /// `io`, active in play.
    Io,
    /// `visible`, clip visibility.
    Visible,
    /// `hea`, current health.
    Hea,
    /// `hmax`, maximum health.
    Hmax,
    /// `ping`, network latency.
    Ping,
    /// `scale`, body scale.
    Scale,
    /// `sit`, crouch progress.
    Sit,
    /// `antigravity`, zero-gravity timer.
    Antigravity,
    /// `tox`, horizontal velocity.
    Tox,
    /// `toy`, vertical velocity.
    Toy,
    /// `tarx`, aim horizontal position.
    Tarx,
    /// `tary`, aim vertical position.
    Tary,
    /// `stand`, grounded flag.
    Stand,
    /// `armored`, armor flag.
    Armored,
    /// `hunt`, target index.
    Hunt,
    /// `botaction`, bot AI state.
    Botaction,
    /// `list_only`, spectator list-only flag.
    ListOnly,
    /// `dead`, dead flag.
    Dead,
    /// `isplayer`, player flag.
    IsPlayer,
    /// `real_hea`, server-authoritative health.
    RealHea,
}

/// The property a key names, `None` for a key this crate keeps no field
/// of.
fn property(key: &str) -> Option<Property> {
    if key == crate::original_names::LIST_ONLY_KEY {
        return Some(Property::ListOnly);
    }
    if key == crate::original_names::DEAD_KEY {
        return Some(Property::Dead);
    }
    if key == crate::original_names::IS_PLAYER_KEY {
        return Some(Property::IsPlayer);
    }
    if key == crate::original_names::REAL_HEA_KEY {
        return Some(Property::RealHea);
    }
    let found = match key {
        "respawns" => Property::Respawns,
        "kills" => Property::Kills,
        "deaths" => Property::Deaths,
        "nickname" => Property::Nickname,
        "login" => Property::Login,
        "auth_id" => Property::AuthId,
        "team" => Property::Team,
        "skin_snapshot" => Property::SkinSnapshot,
        "curwea" => Property::Curwea,
        "io" => Property::Io,
        "visible" => Property::Visible,
        "hea" => Property::Hea,
        "hmax" => Property::Hmax,
        "ping" => Property::Ping,
        "scale" => Property::Scale,
        "sit" => Property::Sit,
        "antigravity" => Property::Antigravity,
        "tox" => Property::Tox,
        "toy" => Property::Toy,
        "tarx" => Property::Tarx,
        "tary" => Property::Tary,
        "stand" => Property::Stand,
        "armored" => Property::Armored,
        "hunt" => Property::Hunt,
        "botaction" => Property::Botaction,
        _ => {
            let owned = key.strip_prefix(SLOT_PREFIX)?;
            let index = owned_slot(owned)?;
            Property::Slot(index)
        }
    };
    Some(found)
}

/// Properties that exist on a regular character clip (`player[key] !==
/// undefined`) without a modeled field here: display clip properties,
/// other initialized character fields and `Object.prototype` members.
const UNMODELED_CHARACTER_PROPERTIES: [&str; 25] = [
    "x",
    "y",
    "alpha",
    "rotation",
    "scaleX",
    "scaleY",
    "currentFrame",
    "totalFrames",
    "children",
    "parent",
    "filters",
    "gui",
    "effects",
    "char",
    "voice",
    "reputation",
    "skill",
    "pressure",
    "waiting",
    "rand",
    "rand2",
    "rand3",
    "randtim",
    "gotoAndStop",
    "gotoAndPlay",
];

/// Whether `key` is a non-undefined property on a regular character clip
/// that [`property`] does not model.
fn is_unmodeled_character_property(key: &str) -> bool {
    if UNMODELED_CHARACTER_PROPERTIES.contains(&key) {
        return true;
    }
    if crate::sound_library::is_prototype_member(key) {
        return true;
    }
    if let Some(rest) = key.strip_prefix("_slot")
        && owned_slot(rest).is_some()
    {
        return true;
    }
    key.starts_with('$')
}

/// The slot a slot property's digits name: `0` to `9`, written as
/// `String(i)` writes them.
fn owned_slot(digits: &str) -> Option<usize> {
    (0..OWNED_SLOTS).find(|index| format!("{index}") == digits)
}

/// The keys `for (prop in obj)` gives of a parsed value with its values:
/// an object's array indices in ascending order, then its other keys in
/// the order written; an array's and a text's indices; none of the
/// others.
fn enumerated(value: SkinValue) -> Vec<(String, SkinValue)> {
    match value {
        SkinValue::Object(entries) => {
            let (mut indices, names): (Vec<_>, Vec<_>) = entries
                .into_iter()
                .partition(|(key, _)| array_index(key).is_some());
            indices.sort_by_key(|(key, _)| array_index(key));
            indices.into_iter().chain(names).collect()
        }
        SkinValue::Array(elements) => elements
            .into_iter()
            .enumerate()
            .map(|(index, element)| (format!("{index}"), element))
            .collect(),
        SkinValue::Text(text) => text
            .encode_utf16()
            .enumerate()
            .map(|(index, unit)| {
                let unit_text = String::from_utf16_lossy(&[unit]);
                (format!("{index}"), SkinValue::Text(unit_text))
            })
            .collect(),
        SkinValue::Undefined | SkinValue::Null | SkinValue::Boolean(_) | SkinValue::Number(_) => {
            Vec::new()
        }
    }
}

/// The array index a key is: the canonical text of an integer below
/// 2^32 - 1.
fn array_index(key: &str) -> Option<u32> {
    let number: u32 = key.parse().ok()?;
    let is_canonical = format!("{number}") == key && number != u32::MAX;
    is_canonical.then_some(number)
}

/// `RELIABLE_FIRST_SYNC_RESPONSE` on a client: the slot, the player's
/// properties as JSON (empty for a player that left) and whether to
/// announce it. The logged message gets the login, the name and the sync
/// type. A connected player's character is in the game and shown, made a
/// player (with a chat line) where it was none, takes each property
/// ([`assign`]) and spawns; announced, it is the trigger initiator (not
/// a spectator), a chat line says so and the map's connection trigger
/// runs. A player that left is out of the game, hidden and dead, with a
/// chat line.
///
/// # Errors
/// [`NetworkStop`] where the original throws (a field missing, no match
/// details, a slot with no character, a value that is not JSON, a
/// property the character does not have) or a callee stops.
///
/// A slot past the players is a spectator's: its stand-in player
/// ([`stand_in_sync`]).
///
/// # Incomplete
/// A player-hosted match's check of which connection may send the
/// message, a property this crate keeps no field of and a value of
/// another type than its field stop.
#[expect(
    clippy::neg_cmp_op_on_partial_ord,
    reason = "A NaN slot is not below the players"
)]
pub(crate) fn first_sync_response(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    parts: &[String],
    is_logged: bool,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let is_hosted_match = if state.multiplayer.pending_connection.is_some() {
        true
    } else {
        let Some(found) = state.multiplayer.match_details.as_ref() else {
            return Err(NetworkStop::new(StopKind::Throws, Site::FirstSyncDetails));
        };
        found.is_p2p()
    };
    if is_hosted_match {
        return Err(NetworkStop::new(
            StopKind::Untranslated,
            Site::PlayerHostedConnection,
        ));
    }
    let index = decode_field(parts.get(1).map(String::as_str))?;
    let missing = NetworkStop::new(StopKind::Throws, Site::FirstSyncParts);
    let is_connected = !parts.get(2).ok_or(missing)?.is_empty();
    let is_announced = !parts.get(3).ok_or(missing)?.is_empty();
    let players_max = state
        .multiplayer
        .match_details
        .as_ref()
        .ok_or(NetworkStop::new(StopKind::Throws, Site::FirstSyncDetails))?
        .players_max();
    if !(index < players_max) {
        let at = placeholder_player(state, index)?;
        log_sync_type(state, is_connected, is_logged)?;
        let flags = SyncFlags {
            is_connected,
            is_announced,
            is_logged,
        };
        return stand_in_sync(
            state,
            world,
            level,
            events,
            (index, at),
            parts,
            flags,
            clock,
        );
    }
    let player = slot(index).filter(|at| *at < world.mens.len());
    log_sync_type(state, is_connected, is_logged)?;
    let Some(at) = player else {
        return Err(NetworkStop::new(StopKind::Throws, Site::FirstSyncPlayer));
    };
    if !is_connected {
        return leave(state, world, level, events, at, is_logged);
    }
    let character = world.mens.get_mut(at).ok_or(CALLEE)?;
    character.io = true;
    character.visible = true;
    if !character.isplayer {
        crate::chat_message::chat_new_message(state, events, lines::ACTOR_SLOT)
            .ok_or_else(|| stopped(state))?;
        world.mens.get_mut(at).ok_or(CALLEE)?.isplayer = true;
    }
    let text = parts.get(2).ok_or(missing)?;
    let parsed = crate::map_load::first_pass::skin_properties::parse_json(text)
        .ok_or(NetworkStop::new(StopKind::Throws, Site::FirstSyncJson))?;
    for (key, value) in enumerated(parsed) {
        let Some(found) = property(&key) else {
            let is_list_only = world
                .mens
                .get(at)
                .is_some_and(|character| character.list_only);
            if !is_list_only && !is_unmodeled_character_property(&key) {
                return Err(NetworkStop::new(StopKind::Throws, Site::FirstSyncProperty));
            }
            return Err(NetworkStop::new(
                StopKind::Untranslated,
                Site::FirstSyncProperty,
            ));
        };
        if is_logged {
            let entry = state.multiplayer.message_log.last_mut().ok_or(CALLEE)?;
            entry.set_detail(&key, value.clone());
        }
        assign(state, world, level, events, (at, found), &value, clock)?;
    }
    crate::spawn::spawn_player_immediately(state, world, events, index)
        .ok_or_else(|| stopped(state))?;
    if is_announced {
        announce(state, world, level, events, (index, at), clock)?;
    }
    Ok(())
}

/// The logged message's login and name, unknown yet, and its sync type.
fn log_sync_type(
    state: &mut State,
    is_connected: bool,
    is_logged: bool,
) -> Result<(), NetworkStop> {
    if !is_logged {
        return Ok(());
    }
    let sync_type = if is_connected {
        details::CONNECTED
    } else {
        details::DISCONNECTED
    };
    let entry = state.multiplayer.message_log.last_mut().ok_or(CALLEE)?;
    entry.set_detail(
        details::LOGIN,
        SkinValue::Text(String::from(details::UNKNOWN)),
    );
    entry.set_detail(
        details::NICKNAME,
        SkinValue::Text(String::from(details::UNKNOWN)),
    );
    entry.set_detail(details::SYNC_TYPE, SkinValue::Text(String::from(sync_type)));
    Ok(())
}

/// `get_placeholder_player(i)`: the stand-in of slot `index`, made
/// ([`PlaceholderPlayer::new`]) where `placeholder_players` holds none;
/// its place in the list.
///
/// # Errors
/// A slot that is no array index, or a list that cannot grow to it, stops
/// as untranslated.
fn placeholder_player(state: &mut State, index: f64) -> Result<usize, NetworkStop> {
    let untranslated = NetworkStop::new(StopKind::Untranslated, Site::FirstSyncPlaceholder);
    let at = slot(index).ok_or(untranslated)?;
    let list = &mut state.main_timeline.level_start.placeholder_players;
    if list.len() <= at {
        list.try_reserve(at + 1 - list.len())
            .map_err(|_| untranslated)?;
        list.resize(at + 1, None);
    }
    let held = list.get_mut(at).ok_or(untranslated)?;
    if held.is_none() {
        *held = Some(PlaceholderPlayer::new());
    }
    Ok(at)
}

/// The three flags of a first state: the player is connected, its
/// connection is announced, the message is logged.
#[derive(Debug, Clone, Copy)]
struct SyncFlags {
    /// The properties are not empty.
    is_connected: bool,
    /// The announce part is not empty.
    is_announced: bool,
    /// The message is logged.
    is_logged: bool,
}

/// The stand-in at `placeholder_players[at]`.
fn stand_in(state: &mut State, at: usize) -> Result<&mut PlaceholderPlayer, NetworkStop> {
    state
        .main_timeline
        .level_start
        .placeholder_players
        .get_mut(at)
        .and_then(Option::as_mut)
        .ok_or(CALLEE)
}

/// `player[key]=value` on a stand-in.
///
/// # Errors
/// A key a plain object would not keep in its order stops as
/// untranslated.
fn set_on_stand_in(
    state: &mut State,
    at: usize,
    key: &str,
    value: SkinValue,
) -> Result<(), NetworkStop> {
    stand_in(state, at)?
        .set(key, value)
        .map_err(|_| NetworkStop::new(StopKind::Untranslated, Site::FirstSyncProperty))
}

/// The first state of a spectator, slot `index` past the players, on its
/// stand-in `placeholder_players[at]`, a plain object: connected, it is
/// in the game and shown (made a player, with a chat line, where it is
/// none), takes every property the state names (the stand-in is
/// list-only, so none is missing; the skin has no setter on a plain
/// object, which throws) and spawns, which a list-only player skips;
/// announced, the trigger initiator is none, a chat line names it and the
/// map's connection trigger runs. Disconnected, it is out of the game,
/// hidden and dead, with a chat line.
///
/// # Errors
/// [`NetworkStop`] where the original throws (a value that is not JSON,
/// a missing property of a stand-in the state made no longer list-only,
/// the skin's setter) or a callee stops; a key a plain object does not
/// keep in its order, the spawn of a stand-in that is no longer
/// list-only and a speaker whose name is no text stop as untranslated.
#[expect(
    clippy::too_many_arguments,
    reason = "The handler's state, its slot, its parts, its flags and its clock"
)]
fn stand_in_sync(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    (index, at): (f64, usize),
    parts: &[String],
    flags: SyncFlags,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    if !flags.is_connected {
        return stand_in_leaves(state, events, at, flags.is_logged);
    }
    set_on_stand_in(state, at, IO_KEY, SkinValue::Boolean(true))?;
    set_on_stand_in(state, at, VISIBLE_KEY, SkinValue::Boolean(true))?;
    if !stand_in(state, at)?.is_player() {
        crate::chat_message::chat_new_message(state, events, lines::ACTOR_SLOT)
            .ok_or_else(|| stopped(state))?;
        set_on_stand_in(
            state,
            at,
            crate::original_names::IS_PLAYER_KEY,
            SkinValue::Boolean(true),
        )?;
    }
    let missing = NetworkStop::new(StopKind::Throws, Site::FirstSyncParts);
    let text = parts.get(2).ok_or(missing)?;
    let parsed = crate::map_load::first_pass::skin_properties::parse_json(text)
        .ok_or(NetworkStop::new(StopKind::Throws, Site::FirstSyncJson))?;
    for (key, value) in enumerated(parsed) {
        let held = stand_in(state, at)?;
        let is_missing = held.get(&key) == Some(SkinValue::Undefined) && !held.is_list_only();
        if is_missing {
            return Err(NetworkStop::new(StopKind::Throws, Site::FirstSyncProperty));
        }
        if flags.is_logged {
            let entry = state.multiplayer.message_log.last_mut().ok_or(CALLEE)?;
            entry.set_detail(&key, value.clone());
        }
        if property(&key) == Some(Property::SkinSnapshot) {
            return Err(NetworkStop::new(
                StopKind::Throws,
                Site::FirstSyncSkinSetter,
            ));
        }
        set_on_stand_in(state, at, &key, value)?;
    }
    spawn_stand_in(stand_in(state, at)?)?;
    if flags.is_announced {
        state.trigger_player_initiator = NO_INITIATOR;
        let held = stand_in(state, at)?;
        let name = held.get(NICKNAME_KEY).ok_or(CALLEE)?.to_text();
        let is_list_only = held.is_list_only();
        if is_list_only {
            let line = format!("{}{name}{}", lines::START, lines::SPECTATING);
            crate::chat_message::chat_new_message(state, events, &line)
                .ok_or_else(|| stopped(state))?;
        } else {
            let line = format!("{}{name}{}", lines::START, lines::CONNECTED);
            crate::chat_message::chat_new_message(state, events, &line)
                .ok_or_else(|| stopped(state))?;
            state.trigger_player_initiator = index;
        }
        run_connection_trigger(state, world, level, events, clock)?;
    }
    Ok(())
}

/// A spectator that left: its stand-in is out of the game, hidden and
/// dead; the logged message gets its login and name; a chat line says it
/// stopped spectating or left.
fn stand_in_leaves(
    state: &mut State,
    events: &mut Events,
    at: usize,
    is_logged: bool,
) -> Result<(), NetworkStop> {
    set_on_stand_in(state, at, IO_KEY, SkinValue::Boolean(false))?;
    set_on_stand_in(state, at, VISIBLE_KEY, SkinValue::Boolean(false))?;
    set_on_stand_in(state, at, HEALTH_KEY, SkinValue::Number(0.0))?;
    set_on_stand_in(
        state,
        at,
        crate::original_names::DEAD_KEY,
        SkinValue::Boolean(true),
    )?;
    let held = stand_in(state, at)?;
    let login = held.get(LOGIN_KEY).ok_or(CALLEE)?;
    let name = held.get(NICKNAME_KEY).ok_or(CALLEE)?;
    let is_list_only = held.is_list_only();
    if is_logged {
        let entry = state.multiplayer.message_log.last_mut().ok_or(CALLEE)?;
        entry.set_detail(details::LOGIN, login);
        entry.set_detail(details::NICKNAME, name.clone());
    }
    let name = name.to_text();
    let line = if is_list_only {
        format!("{}{name}{}", lines::START, lines::NO_LONGER_SPECTATING)
    } else {
        format!("{}{name}{}", lines::START, lines::LEFT)
    };
    crate::chat_message::chat_new_message(state, events, &line).ok_or_else(|| stopped(state))
}

/// The character takes the property `found` as `player[prop]=value`
/// writes it: the skin through the skin setter (with the custom check),
/// a weapon slot through its setter, any other the value itself.
///
/// # Errors
/// [`NetworkStop`] where a setter stops; a value of another type than
/// the field holds stops as untranslated.
fn assign(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    (at, found): (usize, Property),
    value: &SkinValue,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let untyped = NetworkStop::new(StopKind::Untranslated, Site::FirstSyncProperty);
    let number = || match value {
        SkinValue::Number(number) => Ok(*number),
        SkinValue::Undefined
        | SkinValue::Null
        | SkinValue::Boolean(_)
        | SkinValue::Text(_)
        | SkinValue::Array(_)
        | SkinValue::Object(_) => Err(untyped),
    };
    let text = || match value {
        SkinValue::Text(text) => Ok(text.clone()),
        SkinValue::Undefined
        | SkinValue::Null
        | SkinValue::Boolean(_)
        | SkinValue::Number(_)
        | SkinValue::Array(_)
        | SkinValue::Object(_) => Err(untyped),
    };
    let flag = || match value {
        SkinValue::Boolean(boolean) => Ok(*boolean),
        SkinValue::Undefined
        | SkinValue::Null
        | SkinValue::Number(_)
        | SkinValue::Text(_)
        | SkinValue::Array(_)
        | SkinValue::Object(_) => Err(untyped),
    };
    match found {
        Property::Respawns => world.mens.get_mut(at).ok_or(CALLEE)?.respawns = number()?,
        Property::Kills => level.characters.get_mut(at).ok_or(CALLEE)?.kills = number()?,
        Property::Deaths => level.characters.get_mut(at).ok_or(CALLEE)?.deaths = number()?,
        Property::Nickname => level.characters.get_mut(at).ok_or(CALLEE)?.nickname = text()?,
        Property::Login => level.characters.get_mut(at).ok_or(CALLEE)?.login_name = text()?,
        Property::AuthId => level.characters.get_mut(at).ok_or(CALLEE)?.auth_id = number()?,
        Property::Team => world.mens.get_mut(at).ok_or(CALLEE)?.team = number()?,
        Property::Curwea => world.mens.get_mut(at).ok_or(CALLEE)?.curwea = number()?,
        Property::Io => world.mens.get_mut(at).ok_or(CALLEE)?.io = flag()?,
        Property::Visible => world.mens.get_mut(at).ok_or(CALLEE)?.visible = flag()?,
        Property::Hea => world.mens.get_mut(at).ok_or(CALLEE)?.hea = number()?,
        Property::Hmax => world.mens.get_mut(at).ok_or(CALLEE)?.hmax = number()?,
        Property::Ping => world.mens.get_mut(at).ok_or(CALLEE)?.ping = number()?,
        Property::Scale => {
            world.mens.get_mut(at).ok_or(CALLEE)?.scale = VariableValue::Number(number()?);
        }
        Property::Sit => world.mens.get_mut(at).ok_or(CALLEE)?.sit = number()?,
        Property::Antigravity => world.mens.get_mut(at).ok_or(CALLEE)?.antigravity = number()?,
        Property::Tox => world.mens.get_mut(at).ok_or(CALLEE)?.tox = number()?,
        Property::Toy => world.mens.get_mut(at).ok_or(CALLEE)?.toy = number()?,
        Property::Tarx => world.mens.get_mut(at).ok_or(CALLEE)?.tarx = number()?,
        Property::Tary => world.mens.get_mut(at).ok_or(CALLEE)?.tary = number()?,
        Property::Stand => world.mens.get_mut(at).ok_or(CALLEE)?.stand = flag()?,
        Property::Armored => world.mens.get_mut(at).ok_or(CALLEE)?.armored = number()?,
        Property::Hunt => world.mens.get_mut(at).ok_or(CALLEE)?.hunt = number()?,
        Property::Botaction => world.mens.get_mut(at).ok_or(CALLEE)?.botaction = number()?,
        Property::ListOnly => world.mens.get_mut(at).ok_or(CALLEE)?.list_only = flag()?,
        Property::Dead => world.mens.get_mut(at).ok_or(CALLEE)?.dead = flag()?,
        Property::IsPlayer => world.mens.get_mut(at).ok_or(CALLEE)?.isplayer = flag()?,
        Property::RealHea => world.mens.get_mut(at).ok_or(CALLEE)?.real_hea = number()?,
        Property::SkinSnapshot => {
            crate::part_models::set_part_models(state, world, level, events, (at, value), true)?;
        }
        Property::Slot(owned) => {
            crate::multiplayer::relayed::set_weapon_slot(
                state,
                world,
                events,
                (at, owned),
                number()?,
                clock,
            )?;
        }
    }
    Ok(())
}

/// `spawn_player_immediately(stand_in)` on a stand-in player: a
/// list-only stand-in returns at once; one that is no longer list-only
/// throws a `TypeError` when `notspawned` calls `gotoAndStop` on the
/// plain object or when its missing `gui` clip is dereferenced.
///
/// # Errors
/// [`NetworkStop`] with [`StopKind::Throws`] where `spawn_player_immediately`
/// throws on a plain object, or [`StopKind::Untranslated`] if a custom
/// plain `gui` object was supplied.
pub(crate) fn spawn_stand_in(stand_in: &PlaceholderPlayer) -> Result<(), NetworkStop> {
    if stand_in.is_list_only() {
        return Ok(());
    }
    if stand_in.truth(crate::original_names::NOT_SPAWNED_KEY) {
        return Err(NetworkStop::new(
            StopKind::Throws,
            Site::FirstSyncStandInSpawn,
        ));
    }
    if !matches!(stand_in.get(GUI_KEY), Some(SkinValue::Object(_))) {
        return Err(NetworkStop::new(
            StopKind::Throws,
            Site::FirstSyncStandInSpawn,
        ));
    }
    Err(NetworkStop::new(
        StopKind::Untranslated,
        Site::FirstSyncStandInSpawn,
    ))
}

/// An announced connection: a spectator's leaves no trigger initiator, a
/// player's makes it the initiator; a chat line names it; the map's
/// connection trigger runs where it is set.
fn announce(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    (index, at): (f64, usize),
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    state.trigger_player_initiator = NO_INITIATOR;
    let name = level.characters.get(at).ok_or(CALLEE)?.nickname.clone();
    if world.mens.get(at).ok_or(CALLEE)?.list_only {
        let line = format!("{}{name}{}", lines::START, lines::SPECTATING);
        crate::chat_message::chat_new_message(state, events, &line)
            .ok_or_else(|| stopped(state))?;
    } else {
        let line = format!("{}{name}{}", lines::START, lines::CONNECTED);
        crate::chat_message::chat_new_message(state, events, &line)
            .ok_or_else(|| stopped(state))?;
        state.trigger_player_initiator = index;
    }
    run_connection_trigger(state, world, level, events, clock)
}

/// `if(on_user_connected_trigger!==-1) exec_trigger(...)`: the map's
/// connection trigger runs where it is set.
fn run_connection_trigger(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let target = match &level.on_user_connected_trigger {
        VariableValue::Number(number) if *number == NO_TRIGGER => return Ok(()),
        VariableValue::Number(number) => UseTarget::Index(*number),
        VariableValue::Text(text) => UseTarget::Name(text.clone()),
        _ => {
            return Err(NetworkStop::new(
                StopKind::Untranslated,
                Site::FirstSyncTrigger,
            ));
        }
    };
    let shared = core::cell::RefCell::new(clock);
    let read = || shared.borrow_mut().timer();
    let performance = || shared.borrow_mut().performance_now();
    let ran = crate::trigger::exec_trigger(
        &mut crate::trigger::Game {
            state,
            world,
            level,
            events,
            clock: crate::trigger::Clock(&read, Some(&performance)),
        },
        &target,
    );
    if ran.is_none() {
        return Err(stopped(state));
    }
    Ok(())
}

/// A player that left: its character is out of the game, hidden and
/// dead; the logged message gets its login and name; a chat line says
/// it stopped spectating or left.
fn leave(
    state: &mut State,
    world: &mut World,
    level: &Level,
    events: &mut Events,
    at: usize,
    is_logged: bool,
) -> Result<(), NetworkStop> {
    let character = world.mens.get_mut(at).ok_or(CALLEE)?;
    character.io = false;
    character.visible = false;
    character.hea = 0.0;
    character.dead = true;
    let list_only = character.list_only;
    let record = level.characters.get(at).ok_or(CALLEE)?;
    if is_logged {
        let entry = state.multiplayer.message_log.last_mut().ok_or(CALLEE)?;
        entry.set_detail(details::LOGIN, SkinValue::Text(record.login_name.clone()));
        entry.set_detail(details::NICKNAME, SkinValue::Text(record.nickname.clone()));
    }
    let name = &record.nickname;
    let line = if list_only {
        format!("{}{name}{}", lines::START, lines::NO_LONGER_SPECTATING)
    } else {
        format!("{}{name}{}", lines::START, lines::LEFT)
    };
    crate::chat_message::chat_new_message(state, events, &line).ok_or_else(|| stopped(state))
}
