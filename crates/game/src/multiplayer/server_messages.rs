//! Messages of the server a client shows: a service line in the chat and
//! a sound everyone hears.
use crate::contact::{Events, State};
use crate::map_load::first_pass::skin_properties::SkinValue;
use crate::multiplayer::{MessageType, NetworkStop, StopKind};
use crate::site::Site;
use alloc::format;
use alloc::string::String;

/// The message log's key of the service line.
const MESSAGE_KEY: &str = "msg";

/// The prefix of a service line arriving on the player-hosted match's
/// connection while one is open.
const PLAYER_HOSTED_PREFIX: &str = "<font color=\"#333366\">[ Player-hosted server ]</font> ";

/// The prefix of a service line arriving on any other connection while a
/// player-hosted match is open.
const MAIN_SERVER_PREFIX: &str = "<font color=\"#3333aa\">[ Main server ]</font> ";

/// The volume a sound the server names plays at, `custom_volume`.
const SERVER_SOUND_VOLUME: f64 = 2.0;

/// `RELIABLE_SERVICE_MESSAGE`: the server's line goes to the chat and the
/// logged message, prefixed with its source while a player-hosted match
/// is open.
///
/// # Errors
/// [`NetworkStop`] where the chat stops.
pub(crate) fn service_message(
    state: &mut State,
    events: &mut Events,
    index: usize,
    parts: &[String],
) -> Result<(), NetworkStop> {
    let line = match &state.multiplayer.pending_connection {
        Some(pending) => {
            let prefix = if pending.index == Some(index) {
                PLAYER_HOSTED_PREFIX
            } else {
                MAIN_SERVER_PREFIX
            };
            let body = parts.get(1).map_or("undefined", String::as_str);
            Some(format!("{prefix}{body}"))
        }
        None => parts.get(1).cloned(),
    };
    if state.multiplayer.pending_connection.is_some()
        && state.track_mp_logs != 0.0
        && !state.track_mp_logs.is_nan()
        && let Some(entry) = state.multiplayer.message_log.last_mut()
        && let Some(body) = &line
    {
        if let Some(part) = entry.parts.get_mut(1) {
            part.clone_from(body);
        } else {
            entry.parts.push(body.clone());
        }
    }
    let value = line.clone().map_or(SkinValue::Undefined, SkinValue::Text);
    crate::multiplayer::log_detail(state, MESSAGE_KEY, value);
    let text = line.unwrap_or_else(|| String::from("undefined"));
    crate::chat_message::chat_new_message(state, events, &text)
        .ok_or(NetworkStop::new(StopKind::Callee, Site::ServiceMessage))
}

/// `RELIABLE_PLAY_SOUND`: the sound the server names plays everywhere at
/// twice its volume (`play_sound_full` of `DefineSoundSource(name)`),
/// ignored when the hosted-match connection check drops it.
///
/// # Errors
/// [`NetworkStop`] where the original throws (no match details, a
/// stranded channel's callback) or a callee stops.
pub(crate) fn play_sound(
    state: &mut State,
    events: &mut Events,
    index: usize,
    parts: &[String],
) -> Result<(), NetworkStop> {
    if crate::multiplayer::should_ignore_hosted_message(
        &state.multiplayer,
        index,
        MessageType::PlaySound.number(),
        Site::PlaySoundMessage,
    )? {
        return Ok(());
    }
    let name = parts.get(1).cloned();
    crate::positioned_sound::play_sound_source_full(state, events, name, SERVER_SOUND_VOLUME)
        .ok_or_else(|| match crate::thrown::catch(state) {
            Some(exception) => NetworkStop::new(StopKind::Throws, exception.site),
            None => NetworkStop::new(StopKind::Callee, Site::PlaySoundMessage),
        })
}

/// A player's updated score, on the stand-in before the character.
pub(crate) fn update_score(
    state: &mut State,
    level: &mut crate::map_load::level::Level,
    index: usize,
    parts: &[String],
) -> Result<(), NetworkStop> {
    if crate::multiplayer::should_ignore_hosted_message(
        &state.multiplayer,
        index,
        MessageType::PlayerScoreUpdate.number(),
        Site::ScoreMatchDetails,
    )? {
        return Ok(());
    }
    let value =
        |position| crate::multiplayer::decode_field(parts.get(position).map(String::as_str));
    let sender = value(1)?;
    let kills = value(2)?;
    let deaths = value(3)?;
    let Some(at) = crate::atom::slot(sender) else {
        return Ok(());
    };
    if let Some(Some(stand_in)) = state
        .main_timeline
        .level_start
        .placeholder_players
        .get_mut(at)
    {
        let stopped = NetworkStop::new(StopKind::Callee, Site::ScoreMatchDetails);
        stand_in
            .set("kills", SkinValue::Number(kills))
            .map_err(|_| stopped)?;
        stand_in
            .set("deaths", SkinValue::Number(deaths))
            .map_err(|_| stopped)?;
    } else if let Some(player) = level.characters.get_mut(at) {
        player.kills = kills;
        player.deaths = deaths;
    }
    Ok(())
}

/// A refused resurrection clears positive health on the local player.
pub(crate) fn still_dead(
    state: &State,
    world: &mut crate::atom::World,
    index: usize,
) -> Result<(), NetworkStop> {
    if crate::multiplayer::should_ignore_hosted_message(
        &state.multiplayer,
        index,
        MessageType::YouAreStillDead.number(),
        Site::DeadMatchDetails,
    )? {
        return Ok(());
    }
    if let Some(player) = crate::atom::slot(state.mp_myid).and_then(|at| world.mens.get_mut(at))
        && player.hea > 0.0
    {
        player.hea = 0.0;
    }
    Ok(())
}
