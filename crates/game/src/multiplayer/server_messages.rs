//! Messages of the server a client shows: a service line in the chat and
//! a sound everyone hears.
use crate::contact::{Events, State};
use crate::map_load::first_pass::skin_properties::SkinValue;
use crate::multiplayer::{NetworkStop, StopKind};
use crate::site::Site;
use alloc::string::String;

/// The message log's key of the service line.
const MESSAGE_KEY: &str = "msg";

/// The volume a sound the server names plays at, `custom_volume`.
const SERVER_SOUND_VOLUME: f64 = 2.0;

/// `RELIABLE_SERVICE_MESSAGE`: the server's line goes to the chat and the
/// logged message.
///
/// # Errors
/// [`NetworkStop`] where the translation ends (a match hosted by a
/// player, whose lines are marked by where they come from) or the chat
/// stops.
pub(crate) fn service_message(
    state: &mut State,
    events: &mut Events,
    parts: &[String],
) -> Result<(), NetworkStop> {
    if state.multiplayer.pending_connection.is_some() {
        return Err(NetworkStop::new(
            StopKind::Untranslated,
            Site::PlayerHostedConnection,
        ));
    }
    let line = parts.get(1).cloned();
    let value = line.clone().map_or(SkinValue::Undefined, SkinValue::Text);
    crate::multiplayer::log_detail(state, MESSAGE_KEY, value);
    let text = line.unwrap_or_else(|| String::from("undefined"));
    crate::chat_message::chat_new_message(state, events, &text)
        .ok_or(NetworkStop::new(StopKind::Callee, Site::ServiceMessage))
}

/// `RELIABLE_PLAY_SOUND`: the sound the server names plays everywhere at
/// twice its volume (`play_sound_full` of `DefineSoundSource(name)`).
///
/// # Errors
/// [`NetworkStop`] where the original throws (no match details, a
/// stranded channel's callback) or the translation ends (a match hosted
/// by a player, which may hold the message back).
pub(crate) fn play_sound(
    state: &mut State,
    events: &mut Events,
    parts: &[String],
) -> Result<(), NetworkStop> {
    let is_hosted = match &state.multiplayer.match_details {
        _ if state.multiplayer.pending_connection.is_some() => true,
        Some(details) => details.is_p2p(),
        None => return Err(NetworkStop::new(StopKind::Throws, Site::PlaySoundMessage)),
    };
    if is_hosted {
        return Err(NetworkStop::new(
            StopKind::Untranslated,
            Site::PlayerHostedConnection,
        ));
    }
    let name = parts.get(1).cloned();
    crate::positioned_sound::play_sound_source_full(state, events, name, SERVER_SOUND_VOLUME)
        .ok_or_else(|| match crate::thrown::catch(state) {
            Some(exception) => NetworkStop::new(StopKind::Throws, exception.site),
            None => NetworkStop::new(StopKind::Callee, Site::PlaySoundMessage),
        })
}
