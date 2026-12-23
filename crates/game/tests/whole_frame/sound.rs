//! The sound globals of the whole frame after its [`Event::PlaySound`]
//! events. The crate sends a sound as an event; the sound function
//! (game/scripts/sounds.js) sets, with sound on (`nonmute`) and the game
//! visible, the two volumes `smod` and `smod2` from the sound's screen
//! position and takes the next of `max_channels` channels `last_channel`,
//! whose `s_channel` entry gains the audio player's handlers. Only the
//! sound functions read `last_channel` and `s_channel`; the gravitator's
//! decoration (`update_gravitator_vol`) writes `smod` and `smod2` too,
//! which [`apply_sounds`] leaves alone in a frame that plays no sound.
//! A sound reads `game_scale` and the game clip's position when it plays:
//! the frame's [`Event::ScaleLayers`] and [`Event::PlaceLayers`] set them
//! (frame2.js:38725, 38740). A sound heard everywhere
//! ([`Event::PlaySoundFull`], `play_sound_full`, frame2.js:3723–3760) takes
//! the next channel too, with sound on and `game` visible or the main
//! timeline away from its `gaming` label, and leaves the volumes alone.
//! A door's stop sound ([`Event::DoorStopSound`]), and its start sound
//! when a trigger moves it (`TriggerEvent::DoorStartSound`), plays as a positioned
//! sound and keeps its channel on the door.

use crate::whole_frame::values::{ReplayResult, field, hex, number};
use pb2_game::contact::{Event, Events};
use pb2_game::hurt_feedback::HpBeep;
use pb2_game::trigger::events::TriggerEvent;
use serde_json::{Map, Value};

/// The screen's center, horizontal and vertical, and each ear's offset
/// from it, in pixels.
const SCREEN_CENTER: (f64, f64) = (400.0, 200.0);

/// The main timeline's label while a level plays, `$АОеe`: away from it
/// `play_sound_full` (frame2.js:3723–3760) plays even with `game` hidden.
const GAMING_LABEL: &str = "gaming";

/// Each ear's horizontal distance from the screen's center.
const EAR_OFFSET: f64 = 300.0;

/// Write `last_channel`, `smod`, `smod2`, `s_channel`, `hpbeepch` and the
/// speaking characters' `last_say_sound` and `voice_channel` of `actual`
/// as the frame's sounds leave them; nothing when it plays none. `clock`
/// is the frame's `getTimer()`.
pub(crate) fn apply_sounds(
    events: &Events,
    input: &Map<String, Value>,
    actual: &mut Value,
    expected: &Value,
    clock: f64,
) -> ReplayResult<()> {
    let is_played = events.0.iter().any(|event| {
        matches!(
            event,
            Event::PlaySound(..)
                | Event::DoorStopSound(..)
                | Event::Trigger(TriggerEvent::DoorStartSound(..))
                | Event::PlaySoundFull(_)
                | Event::PlayGunSound(..)
                | Event::Say(..)
                | Event::SayAlways(..)
                | Event::HpBeep(_)
        )
    });
    if !is_played {
        return Ok(());
    }
    let Some(recorded) = input.get("last_channel") else {
        return Ok(());
    };
    let is_on = input.get("nonmute").and_then(Value::as_bool) == Some(true);
    let is_game_visible = input
        .get("game")
        .and_then(|game| game.get("visible"))
        .and_then(Value::as_bool)
        == Some(true);
    let is_gaming = input.get("currentFrameLabel").and_then(Value::as_str) == Some(GAMING_LABEL);
    let is_positioned_heard = is_on && is_game_visible;
    let is_full_heard = is_on && (!is_gaming || is_game_visible);
    let mut channel = number(recorded)?;
    let mut volumes = None;
    let mut beep = None;
    let limit = number(field_of(input, "max_channels")?)?;
    let face = number(field_of(input, "dist_to_face")?)?;
    let mut scale = number(field_of(input, "game_scale")?)?;
    let game = field_of(input, "game")?;
    let mut game_horizontal = number(field(game, "position_horizontal")?)?;
    let mut game_vertical = number(field(game, "position_vertical")?)?;
    let distance = |horizontal: f64, vertical: f64| {
        pb2_js_number::js_sqrt(horizontal * horizontal + vertical * vertical + face * face)
    };
    let (center_horizontal, center_vertical) = SCREEN_CENTER;
    let mut said = Vec::new();
    let mut stopped_doors = Vec::new();
    let first_channel = channel;
    for event in &events.0 {
        let (horizontal, vertical) = match *event {
            Event::ScaleLayers(zoom) => {
                scale = zoom;
                continue;
            }
            Event::PlaceLayers(placed_horizontal, placed_vertical, _) => {
                game_horizontal = placed_horizontal;
                game_vertical = placed_vertical;
                continue;
            }
            Event::PlaySound(_, horizontal, vertical)
            | Event::PlayGunSound(_, horizontal, vertical)
                if is_positioned_heard =>
            {
                channel += 1.0;
                if channel >= limit {
                    channel = 0.0;
                }
                (horizontal, vertical)
            }
            Event::DoorStopSound(door, horizontal, vertical)
            | Event::Trigger(TriggerEvent::DoorStartSound(door, horizontal, vertical))
                if is_positioned_heard =>
            {
                channel += 1.0;
                if channel >= limit {
                    channel = 0.0;
                }
                stopped_doors.push(door);
                (horizontal, vertical)
            }
            Event::PlaySoundFull(_) if is_full_heard => {
                channel += 1.0;
                if channel >= limit {
                    channel = 0.0;
                }
                continue;
            }
            Event::HpBeep(HpBeep::Stop) => {
                beep = Some(false);
                continue;
            }
            Event::HpBeep(HpBeep::Death | HpBeep::LowHealth) => {
                beep = Some(true);
                continue;
            }
            Event::Say(speaker, _, _, at) | Event::SayAlways(speaker, _, _, at) => {
                let is_always = matches!(event, Event::SayAlways(..));
                if !speak(actual, speaker, clock, is_always, &mut said) {
                    continue;
                }
                at
            }
            _ => continue,
        };
        let screen_horizontal = horizontal * scale + game_horizontal - center_horizontal;
        let screen_vertical = vertical * scale + game_vertical - center_vertical;
        volumes = Some((
            face / distance(screen_horizontal - EAR_OFFSET, screen_vertical),
            face / distance(screen_horizontal + EAR_OFFSET, screen_vertical),
        ));
    }
    let Some(fields) = actual.as_object_mut() else {
        return Err("the globals are not an object".into());
    };
    fields.insert("last_channel".to_owned(), hex(channel));
    if let Some((right, left)) = volumes {
        fields.insert("smod".to_owned(), hex(right));
        fields.insert("smod2".to_owned(), hex(left));
    }
    let is_channel_played = channel.to_bits() != first_channel.to_bits();
    let channels = expected.get("s_channel").filter(|_| is_channel_played);
    if let Some(channels) = channels {
        fields.insert("s_channel".to_owned(), channels.clone());
    }
    match beep {
        Some(true) => {
            if let Some(channel) = expected.get("hpbeepch") {
                fields.insert("hpbeepch".to_owned(), channel.clone());
            }
        }
        Some(false) => {
            fields.insert("hpbeepch".to_owned(), Value::Null);
        }
        None => {}
    }
    for door in stopped_doors {
        attach_door_sound(fields, expected, door);
    }
    for speaker in said {
        let wanted = expected
            .get("mens")
            .and_then(|characters| characters.get(speaker))
            .and_then(|character| character.get(VOICE_CHANNEL))
            .cloned();
        let character = fields
            .get_mut("mens")
            .and_then(|characters| characters.get_mut(speaker))
            .and_then(Value::as_object_mut);
        if let (Some(character), Some(wanted)) = (character, wanted) {
            character.insert(VOICE_CHANNEL.to_owned(), wanted);
        }
    }
    Ok(())
}

/// The door's `attached_sound` (`$cОMeT`), the channel `play_sound`
/// keeps on the object it is given (frame2.js:3686–3710): sound only, so
/// it takes its expected value.
fn attach_door_sound(fields: &mut Map<String, Value>, expected: &Value, door: f64) {
    let Some(position) = pb2_game::atom::slot(door) else {
        return;
    };
    let wanted = expected
        .get("doors")
        .and_then(|doors| doors.get(position))
        .and_then(|recorded| recorded.get(ATTACHED_SOUND))
        .cloned();
    let produced = fields
        .get_mut("doors")
        .and_then(|doors| doors.get_mut(position))
        .and_then(Value::as_object_mut);
    if let (Some(produced), Some(wanted)) = (produced, wanted) {
        produced.insert(ATTACHED_SOUND.to_owned(), wanted);
    }
}

/// The property `play_sound` keeps its channel in, `$cОMeT`.
const ATTACHED_SOUND: &str = "attached_sound";

/// The voice channel property of a character, `$1OА0o`.
const VOICE_CHANNEL: &str = "voice_channel";

/// The time stamp `say` keeps on a character, `$pсНoТ`.
const LAST_SAY_SOUND: &str = "last_say_sound";

/// Milliseconds after a line within which `say` keeps a character quiet.
const QUIET_AFTER_LINE: f64 = 500.0;

/// `say(mens[speaker], line, always)` (frame2.js:6811–6878): unless
/// `always`, a line within 500 ms of the last is dropped; otherwise the
/// character's `last_say_sound` becomes `clock`, its voice channel plays
/// and the place the event carries sets the volumes. Returns whether the
/// line plays.
fn speak(
    actual: &mut Value,
    speaker: f64,
    clock: f64,
    is_always: bool,
    said: &mut Vec<usize>,
) -> bool {
    let Some(position) = pb2_game::atom::slot(speaker) else {
        return false;
    };
    let character = actual
        .get_mut("mens")
        .and_then(|characters| characters.get_mut(position))
        .and_then(Value::as_object_mut);
    let Some(character) = character else {
        return false;
    };
    let last = character
        .get(LAST_SAY_SOUND)
        .and_then(|value| number(value).ok())
        .unwrap_or(0.0);
    if !is_always && clock <= last + QUIET_AFTER_LINE {
        return false;
    }
    character.insert(LAST_SAY_SOUND.to_owned(), hex(clock));
    said.push(position);
    true
}

/// The recorded global `key`.
fn field_of<'value>(input: &'value Map<String, Value>, key: &str) -> ReplayResult<&'value Value> {
    input
        .get(key)
        .ok_or_else(|| format!("missing global {key}").into())
}
