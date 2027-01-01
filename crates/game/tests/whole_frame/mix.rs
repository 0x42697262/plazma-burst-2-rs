//! The master volume and the looping sounds' transforms of the whole
//! frame. A `SoundTransform` answers `volume` and the four pans through
//! getters over the data fields `_volume`, `_leftToLeft`, `_leftToRight`,
//! `_rightToLeft` and `_rightToRight`, which the whole scope records since
//! the input-script captures (tools/oracle/physics-scope.ts
//! `soundTransformFields`). The master volume `vol` scales the
//! gravitator's hum and every positioned sound. Captures older than that
//! hold no such field: there these globals are kept as recorded.

use crate::whole_frame::Game;
use crate::whole_frame::values::{ReplayResult, field, hex, number, object};
use pb2_game::contact::{Event, Events};
use pb2_game::gravitator_sound::{LoopSound, LoopSoundAction, SoundTransform};
use serde_json::{Map, Value};

/// The master volume's global.
const MASTER_VOLUME: &str = "vol";

/// The data field of a `SoundTransform`'s `volume`.
const VOLUME_FIELD: &str = "_volume";

/// The fields of a `SoundTransform`, `volume` first.
const TRANSFORM_FIELDS: [&str; 5] = [
    VOLUME_FIELD,
    "_leftToLeft",
    "_leftToRight",
    "_rightToLeft",
    "_rightToRight",
];

/// The looping sounds' transforms, by global.
fn transform_of<'state>(game: &'state mut Game, key: &str) -> Option<&'state mut SoundTransform> {
    let mix = &mut game.state.sound_mix;
    match key {
        "gravitator_transform" => Some(&mut mix.gravitator_transform),
        "mus_transform" => Some(&mut mix.mus_transform),
        "am_base_transform" => Some(&mut mix.am_base_transform),
        "am_wind_transform" => Some(&mut mix.am_wind_transform),
        "main_song_transform" => Some(&mut mix.main_song_transform),
        _ => None,
    }
}

/// Whether `value` holds the recorded `SoundTransform` fields.
fn is_recorded(value: &Value) -> bool {
    value.get(VOLUME_FIELD).is_some()
}

/// A recorded `SoundTransform`.
fn transform(value: &Value) -> ReplayResult<SoundTransform> {
    Ok(SoundTransform {
        volume: number(field(value, VOLUME_FIELD)?)?,
        left_to_left: number(field(value, "_leftToLeft")?)?,
        left_to_right: number(field(value, "_leftToRight")?)?,
        right_to_left: number(field(value, "_rightToLeft")?)?,
        right_to_right: number(field(value, "_rightToRight")?)?,
    })
}

/// `recorded` with the fields of `found`.
fn transform_over(recorded: &Value, found: &SoundTransform) -> ReplayResult<Value> {
    let mut fields = object(recorded)?.clone();
    let values = [
        found.volume,
        found.left_to_left,
        found.left_to_right,
        found.right_to_left,
        found.right_to_right,
    ];
    for (name, value) in TRANSFORM_FIELDS.iter().zip(values) {
        fields.insert((*name).to_owned(), hex(value));
    }
    Ok(Value::Object(fields))
}

/// Load the master volume or a looping sound's transform; false for any
/// other global, or one recorded without its fields.
pub(crate) fn load_mix_global(game: &mut Game, key: &str, value: &Value) -> ReplayResult<bool> {
    if !is_recorded(value) {
        return Ok(false);
    }
    if key == MASTER_VOLUME {
        game.state.sound_mix.master_volume = number(field(value, VOLUME_FIELD)?)?;
        return Ok(true);
    }
    let Some(target) = transform_of(game, key) else {
        return Ok(false);
    };
    *target = transform(value)?;
    Ok(true)
}

/// The master volume or a looping sound's transform after the frame, over
/// its recorded value; `None` for any other global.
pub(crate) fn dump_mix_global(
    game: &mut Game,
    key: &str,
    before: &Value,
) -> ReplayResult<Option<Value>> {
    if !is_recorded(before) {
        return Ok(None);
    }
    if key == MASTER_VOLUME {
        let mut fields = object(before)?.clone();
        fields.insert(
            VOLUME_FIELD.to_owned(),
            hex(game.state.sound_mix.master_volume),
        );
        return Ok(Some(Value::Object(fields)));
    }
    let Some(found) = transform_of(game, key) else {
        return Ok(None);
    };
    let found = *found;
    Ok(Some(transform_over(before, &found)?))
}

/// The channel global each looping sound plays on, and its transform's.
fn channel_and_transform(sound: LoopSound) -> (&'static str, &'static str) {
    match sound {
        LoopSound::Gravitator => ("gravitatorch", "gravitator_transform"),
        LoopSound::Music => ("musch", "mus_transform"),
        LoopSound::AmbientWind => ("@wind_channel", "am_wind_transform"),
        LoopSound::AmbientBase => ("@base_channel", "am_base_transform"),
        LoopSound::MainSong => ("main_song_ch", "main_song_transform"),
    }
}

/// The channel's transform property, `soundTransform`.
const CHANNEL_TRANSFORM: &str = "sound_transform";

/// Write the looping sounds' channels of `actual` as the frame's
/// [`Event::LoopSound`] events leave them, when the capture records the
/// transforms' fields: a mix makes the channel's `soundTransform` the
/// transform object itself (the music's; a channel keeps it as plain
/// data), which then holds the transform's value after the frame; a
/// play or a stop gives the channel global the audio player's new
/// channel, which only sound code reads, so it takes its recorded
/// value.
pub(crate) fn apply_loop_sounds(
    events: &Events,
    input: &Map<String, Value>,
    actual: &mut Value,
    expected: &Value,
) -> ReplayResult<()> {
    let is_captured = input.get(MASTER_VOLUME).is_some_and(is_recorded);
    if !is_captured {
        return Ok(());
    }
    let Some(fields) = actual.as_object_mut() else {
        return Err("the globals are not an object".into());
    };
    for event in &events.0 {
        let Event::LoopSound(sound, action) = event else {
            continue;
        };
        let (name, transform_name) = channel_and_transform(*sound);
        match action {
            LoopSoundAction::Mix(_) => {
                let Some(mixed) = fields.get(transform_name).cloned() else {
                    continue;
                };
                let Some(channel) = fields.get_mut(name).and_then(Value::as_object_mut) else {
                    continue;
                };
                channel.insert(CHANNEL_TRANSFORM.to_owned(), mixed);
            }
            LoopSoundAction::Play(_) | LoopSoundAction::Stop => {
                if let Some(wanted) = expected.get(name) {
                    fields.insert(name.to_owned(), wanted.clone());
                }
            }
            LoopSoundAction::Ended => {
                if let Some(channel) = fields.get_mut(name).and_then(Value::as_object_mut) {
                    if channel.contains_key("isPlaying") {
                        channel.insert("isPlaying".to_owned(), Value::Bool(false));
                    }
                    if let Some(values) = channel
                        .get_mut(CHANNEL_TRANSFORM)
                        .and_then(|transform| transform.get_mut("_proxied_update_callback"))
                        .and_then(|set| set.get_mut("values"))
                        .and_then(Value::as_array_mut)
                    {
                        values.pop();
                    }
                }
                if let Some(values) = fields
                    .get_mut(transform_name)
                    .and_then(|transform| transform.get_mut("_proxied_update_callback"))
                    .and_then(|set| set.get_mut("values"))
                    .and_then(Value::as_array_mut)
                {
                    values.pop();
                }
            }
        }
    }
    Ok(())
}
