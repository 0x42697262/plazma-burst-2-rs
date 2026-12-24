//! The sound globals of the whole frame after its [`Event::PlaySound`]
//! events. The crate sends a sound as an event; the sound function
//! (game/scripts/sounds.js) sets, with sound on (`nonmute`) and the game
//! visible, the two volumes `smod` and `smod2` from the sound's screen
//! position and takes the next of `max_channels` channels `last_channel`,
//! whose `s_channel` entry gains the audio player's handlers. Only the
//! sound functions read `last_channel` and `s_channel`; the gravitator's
//! decoration (`update_gravitator_vol`) writes `smod` and `smod2` too,
//! which [`apply_sounds`] leaves alone in a frame that plays no sound;
//! in a level with decorations their mix (frame2.js:43237–43238, at the
//! frame's [`LoopSoundAction::Mix`] of the hum) writes over the volumes of
//! the sounds before it.
//! A sound reads `game_scale` and the game clip's position when it plays:
//! the frame's [`Event::ScaleLayers`] and [`Event::PlaceLayers`] set them
//! (frame2.js:38725, 38740), and the local player's death shake
//! ([`Event::ShakeView`], 35196–35200 and 35216–35220) and a teleport
//! ([`Event::MoveView`]) move them. A sound heard everywhere
//! ([`Event::PlaySoundFull`], `play_sound_full`, frame2.js:3723–3760) takes
//! the next channel too, with sound on and `game` visible or the main
//! timeline away from its `gaming` label, and leaves the volumes alone.
//! A sound that threw on its ear volumes ([`Event::SoundThrew`]) set
//! them and takes no channel; one on a slot a throw stranded its callback
//! in ([`Event::SoundOnStrandedChannel`],
//! [`Event::FullSoundOnStrandedChannel`]) sets only the master volume.
//! A door's stop sound ([`Event::DoorStopSound`]), and its start sound
//! when a trigger moves it (`TriggerEvent::DoorStartSound`), plays as a positioned
//! sound and keeps its channel on the door.

use crate::whole_frame::globals::{GRAVITATOR_DECORS, gravitator_decors};
use crate::whole_frame::values::{ReplayResult, field, hex, number};
use pb2_game::contact::{Event, Events};
use pb2_game::gravitator_sound::{LoopSound, LoopSoundAction};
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
/// as the frame's sounds leave them; nothing when it plays none. A line's
/// `getTimer()` is the one its event carries, read where `say` reads it.
pub(crate) fn apply_sounds(
    events: &Events,
    input: &Map<String, Value>,
    actual: &mut Value,
    expected: &Value,
) -> ReplayResult<()> {
    let is_played = events.0.iter().any(|event| {
        matches!(
            event,
            Event::PlaySound(..)
                | Event::SoundThrew(..)
                | Event::SoundOnStrandedChannel(..)
                | Event::FullSoundOnStrandedChannel
                | Event::PlayVehicleSound(..)
                | Event::DoorStopSound(..)
                | Event::Trigger(TriggerEvent::DoorStartSound(..) | TriggerEvent::NamedSound(..))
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
    let has_decors = match input.get(GRAVITATOR_DECORS) {
        Some(decors) => !gravitator_decors(input, decors)?.is_empty(),
        None => false,
    };
    let is_mixed_over = has_decors && is_gaming;
    let mut said = Vec::new();
    let mut stopped_doors = Vec::new();
    let first_channel = channel;
    let mut channel_mixes: Vec<(f64, ChannelMix)> = Vec::new();
    for event in &events.0 {
        let (horizontal, vertical) = match *event {
            Event::ScaleLayers(zoom) => {
                scale = zoom;
                continue;
            }
            Event::PlaceLayers(placed_horizontal, placed_vertical, _)
            | Event::ShakeView(placed_horizontal, placed_vertical)
            | Event::MoveView(placed_horizontal, placed_vertical) => {
                game_horizontal = placed_horizontal;
                game_vertical = placed_vertical;
                continue;
            }
            Event::PlaySound(_, horizontal, vertical)
            | Event::PlayGunSound(_, horizontal, vertical)
            | Event::PlayVehicleSound(_, horizontal, vertical)
                if is_positioned_heard =>
            {
                channel_mixes.push((channel, ChannelMix::Positioned));
                channel += 1.0;
                if channel >= limit {
                    channel = 0.0;
                }
                (horizontal, vertical)
            }
            Event::SoundThrew(horizontal, vertical, _) if is_positioned_heard => {
                channel_mixes.push((channel, ChannelMix::Positioned));
                (horizontal, vertical)
            }
            Event::SoundOnStrandedChannel(horizontal, vertical) if is_positioned_heard => {
                channel_mixes.push((channel, ChannelMix::Volume));
                (horizontal, vertical)
            }
            Event::FullSoundOnStrandedChannel if is_full_heard => {
                channel_mixes.push((channel, ChannelMix::Volume));
                continue;
            }
            Event::Trigger(TriggerEvent::NamedSound(_, horizontal, vertical))
                if is_positioned_heard =>
            {
                channel_mixes.push((channel, ChannelMix::Positioned));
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
                channel_mixes.push((channel, ChannelMix::Positioned));
                channel += 1.0;
                if channel >= limit {
                    channel = 0.0;
                }
                stopped_doors.push(door);
                (horizontal, vertical)
            }
            Event::LoopSound(LoopSound::Gravitator, LoopSoundAction::Mix(_)) if is_mixed_over => {
                volumes = None;
                continue;
            }
            Event::PlaySoundFull(_) if is_full_heard => {
                channel_mixes.push((channel, ChannelMix::Full));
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
            Event::Say(speaker, _, _, at, said_at)
            | Event::SayAlways(speaker, _, _, at, said_at) => {
                let is_always = matches!(event, Event::SayAlways(..));
                if !speak(actual, speaker, said_at, is_always, &mut said) {
                    continue;
                }
                at
            }
            _ => continue,
        };
        let screen_horizontal = horizontal * scale + game_horizontal - center_horizontal;
        let screen_vertical = vertical * scale + game_vertical - center_vertical;
        let placed = (
            face / distance(screen_horizontal - EAR_OFFSET, screen_vertical),
            face / distance(screen_horizontal + EAR_OFFSET, screen_vertical),
        );
        volumes = Some(placed);
        if let Some((_, mix)) = channel_mixes.last_mut()
            && matches!(mix, ChannelMix::Positioned)
            && !matches!(event, Event::Say(..) | Event::SayAlways(..))
        {
            *mix = ChannelMix::Placed(placed);
        }
    }
    let Some(fields) = actual.as_object_mut() else {
        return Err("the globals are not an object".into());
    };
    fields.insert("last_channel".to_owned(), hex(channel));
    if let Some((right, left)) = volumes {
        fields.insert("smod".to_owned(), hex(right));
        fields.insert("smod2".to_owned(), hex(left));
    }
    let is_channel_played =
        channel.to_bits() != first_channel.to_bits() || !channel_mixes.is_empty();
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
    mix_channels(fields, input, expected, &channel_mixes)?;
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
/// character's `last_say_sound` becomes `clock`, the `getTimer()` the line
/// was said at, its voice channel plays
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

/// What a sound writes into the transform `vol3d[channel]` (`$leoHo`) it
/// plays with.
#[derive(Debug, Clone, Copy)]
enum ChannelMix {
    /// A positioned sound before its place is known.
    Positioned,
    /// A positioned sound (`play_sound`, frame2.js:3651–3681): the master
    /// volume, `leftToLeft` the right ear's `smod2` and `rightToRight` the
    /// left ear's `smod`, the cross pans 0.
    Placed((f64, f64)),
    /// A sound heard everywhere (`play_sound_full`, 3723–3741): the master
    /// volume and the plain mix.
    Full,
    /// A sound that threw when it wrote the master volume into a slot a
    /// throw stranded its callback in (3667, 3735): the master volume
    /// only.
    Volume,
}

/// The transforms of `vol3d` the frame's sounds wrote, when the capture
/// records their fields ([`crate::whole_frame::mix`]): each takes the master volume
/// `vol` and its mix.
fn mix_channels(
    fields: &mut Map<String, Value>,
    input: &Map<String, Value>,
    expected: &Value,
    channel_mixes: &[(f64, ChannelMix)],
) -> ReplayResult<()> {
    let Some(master) = input.get("vol").and_then(|vol| vol.get("_volume")) else {
        return Ok(());
    };
    let master = number(master)?;
    for (channel, mix) in channel_mixes {
        let Some(position) = pb2_game::atom::slot(*channel) else {
            continue;
        };
        take_callbacks(fields, expected, position);
        let (left_to_left, right_to_right) = match *mix {
            ChannelMix::Placed((left_ear, right_ear)) => (right_ear, left_ear),
            ChannelMix::Full => (1.0, 1.0),
            ChannelMix::Positioned => continue,
            ChannelMix::Volume => {
                let target = fields
                    .get_mut("vol3d")
                    .and_then(|channels| channels.get_mut(position))
                    .and_then(Value::as_object_mut);
                if let Some(target) = target {
                    target.insert("_volume".to_owned(), hex(master));
                }
                continue;
            }
        };
        let target = fields
            .get_mut("vol3d")
            .and_then(|channels| channels.get_mut(position))
            .and_then(Value::as_object_mut);
        let Some(target) = target else {
            continue;
        };
        target.insert("_volume".to_owned(), hex(master));
        target.insert("_leftToLeft".to_owned(), hex(left_to_left));
        target.insert("_leftToRight".to_owned(), hex(0.0));
        target.insert("_rightToRight".to_owned(), hex(right_to_right));
        target.insert("_rightToLeft".to_owned(), hex(0.0));
    }
    follow_door_channels(fields, input, channel_mixes);
    Ok(())
}

/// The update callbacks of the transform `vol3d[slot]`
/// (`_proxied_update_callback`, flash.js:3645–3653), where the capture
/// records them: a sound on the slot stops the slot's channel, whose
/// disposal removes its callback, and its play adds one (libs/audio.js:
/// 225–234, 278), which stays when the play throws. They are the audio
/// player's, sound only, so they take their expected value; whether the
/// slot holds a stranded one is [`is_stranded`], which the crate models.
fn take_callbacks(fields: &mut Map<String, Value>, expected: &Value, slot: usize) {
    let wanted = expected
        .get("vol3d")
        .and_then(|channels| channels.get(slot))
        .and_then(|transform| transform.get(CALLBACKS))
        .cloned();
    let target = fields
        .get_mut("vol3d")
        .and_then(|channels| channels.get_mut(slot))
        .and_then(Value::as_object_mut);
    if let (Some(wanted), Some(target)) = (wanted, target) {
        target.insert(CALLBACKS.to_owned(), wanted);
    }
}

/// The field of a `SoundTransform` that holds its update callbacks.
const CALLBACKS: &str = "_proxied_update_callback";

/// The fields of a `SoundTransform` its update callback gives the gains.
const GAIN_FIELDS: [&str; 3] = ["_volume", "_leftToLeft", "_rightToRight"];

/// Whether the transform of the slot `last_channel` of `globals` holds an
/// update callback with a volume that is not finite: a play threw there
/// and left its callback (libs/audio.js:225–234), so every later change
/// of the transform throws
/// ([`pb2_game::gravitator_sound::SoundMix::stranded_callback`]). A play
/// adds its callback after it writes the volumes, so a callback beside a
/// volume that is not finite is that play's, and a name the library lacks
/// adds none. `None` where the capture does not record the transform's
/// callbacks.
pub(crate) fn is_stranded(globals: &Map<String, Value>) -> Option<bool> {
    let transform = globals
        .get("last_channel")
        .and_then(|channel| number(channel).ok())
        .and_then(pb2_game::atom::slot)
        .and_then(|slot| globals.get("vol3d")?.get(slot))?;
    let has_callback = !transform
        .get(CALLBACKS)?
        .get("values")
        .and_then(Value::as_array)?
        .is_empty();
    let is_volume_lost = GAIN_FIELDS.iter().any(|name| {
        transform
            .get(*name)
            .and_then(|value| number(value).ok())
            .is_some_and(|value| !value.is_finite())
    });
    Some(has_callback && is_volume_lost)
}

/// How the crate's stranded slot differs from the one the frame's
/// recorded globals after it show ([`is_stranded`]), if it does and the
/// capture records it.
pub(crate) fn stranded_difference(
    state: &pb2_game::contact::State,
    expected: &Map<String, Value>,
) -> Option<String> {
    let wanted = is_stranded(expected)?;
    let produced = state.sound_mix.stranded_callback;
    if wanted == produced {
        return None;
    }
    Some(format!(
        "stranded callback at last_channel: expected {wanted}, actual {produced}"
    ))
}

/// A sound played on a channel slot stops the channel the slot held
/// (`$oрАТA[$1oсАM].stop()`, frame2.js:3652–3653 and 3728–3729): a door's
/// channel still in that slot is disposed of, `isPlaying` false
/// (libs/audio.js:266–273, 295–301).
fn stop_door_channel(fields: &mut Map<String, Value>, door: usize) {
    let sound = fields
        .get_mut("doors")
        .and_then(|list| list.get_mut(door))
        .and_then(|found| found.get_mut("attached_sound"))
        .and_then(Value::as_object_mut);
    if let Some(sound) = sound {
        sound.insert("isPlaying".to_owned(), Value::Bool(false));
    }
}

/// The fields of a `SoundTransform` a channel shares with `vol3d`.
const TRANSFORM_FIELDS: [&str; 5] = [
    "_volume",
    "_leftToLeft",
    "_leftToRight",
    "_rightToLeft",
    "_rightToRight",
];

/// A door's sound channel keeps the transform it played with:
/// `vol3d[channel]` itself, not a copy, for a sound whose `custom_volume`
/// is 1 (game/scripts/flash.js:95–116, libs/audio.js:303). A later sound
/// on that channel rewrites `vol3d[channel]`, which the door's channel
/// then shows. The sample records copies; replay-values.ts reads the
/// shared slot from the sample's object identities into
/// `door_sound_slots`, and without it the channel's transform is the one
/// of `vol3d` whose fields it held before the frame, when exactly one
/// does.
fn follow_door_channels(
    fields: &mut Map<String, Value>,
    input: &Map<String, Value>,
    channel_mixes: &[(f64, ChannelMix)],
) {
    let transform_of = |value: Option<&Value>| -> Option<Vec<Value>> {
        let value = value?;
        TRANSFORM_FIELDS
            .iter()
            .map(|name| value.get(*name).cloned())
            .collect()
    };
    let Some(channels) = input.get("vol3d").and_then(Value::as_array) else {
        return;
    };
    let Some(doors) = input.get("doors").and_then(Value::as_array) else {
        return;
    };
    let played: Vec<usize> = channel_mixes
        .iter()
        .filter_map(|(channel, _)| pb2_game::atom::slot(*channel))
        .collect();
    let written: Vec<usize> = channel_mixes
        .iter()
        .filter(|(_, mix)| !matches!(mix, ChannelMix::Positioned))
        .filter_map(|(channel, _)| pb2_game::atom::slot(*channel))
        .collect();
    for (door, recorded) in doors.iter().enumerate() {
        let held = transform_of(
            recorded
                .get("attached_sound")
                .and_then(|sound| sound.get("sound_transform")),
        );
        let Some(held) = held else {
            continue;
        };
        let matching: Vec<usize> = channels
            .iter()
            .enumerate()
            .filter(|(_, channel)| transform_of(Some(channel)).as_ref() == Some(&held))
            .map(|(position, _)| position)
            .collect();
        let shared = input
            .get("door_sound_slots")
            .and_then(|slots| slots.get(door))
            .and_then(Value::as_u64)
            .and_then(|slot| usize::try_from(slot).ok());
        let channel = match (shared, matching.as_slice()) {
            (Some(slot), _) => slot,
            (None, [only]) => *only,
            (None, _) => continue,
        };
        if played.contains(&channel) {
            stop_door_channel(fields, door);
        }
        if !written.contains(&channel) {
            continue;
        }
        let now = fields
            .get("vol3d")
            .and_then(|list| list.get(channel))
            .and_then(Value::as_object)
            .cloned();
        let target = fields
            .get_mut("doors")
            .and_then(|list| list.get_mut(door))
            .and_then(|found| found.get_mut("attached_sound"))
            .and_then(|sound| sound.get_mut("sound_transform"))
            .and_then(Value::as_object_mut);
        if let (Some(now), Some(target)) = (now, target) {
            for name in TRANSFORM_FIELDS {
                if let Some(value) = now.get(name) {
                    target.insert(name.to_owned(), value.clone());
                }
            }
        }
    }
}
