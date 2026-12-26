//! The map's songs `custom_songs` and the global `current_song` of a
//! sample. The sampler records of a song only what the sampled functions
//! name: its `volume`, `target_volume` and `channel` (a `new
//! SoundChannel()`, whose `isPlaying` is `false`, until it plays). The rest
//! takes a registration's value for a song with no address: a `new
//! Sound()` with nothing loaded, which is every song of the test maps
//! (the oracle serves no song). `current_song_slot`, which
//! `replay-values.ts` adds, says which song of the list `current_song` is.

use crate::whole_frame::values::{ReplayResult, field, flag, hex, is_undefined, number};
use pb2_game::contact::State;
use pb2_game::custom_song::CurrentSong;
use pb2_game::map_load::level::Level;
use pb2_game::map_load::song::{CustomSong, SongChannel, SongSound};
use pb2_game::region::UseTarget;
use serde_json::{Map, Value, json};

/// The recorded name of the song list.
pub(crate) const CUSTOM_SONGS: &str = "custom_songs";

/// The recorded name of the current song.
pub(crate) const CURRENT_SONG: &str = "@current_song";

/// The index `replay-values.ts` gives the current song in the list.
pub(crate) const CURRENT_SONG_SLOT: &str = "current_song_slot";

/// The recorded name of a song's target volume.
const TARGET_VOLUME: &str = "@target_volume";

/// The callback of a song with none.
const NO_CALLBACK: f64 = -1.0;

/// One recorded song.
fn song(recorded: &Value) -> ReplayResult<CustomSong> {
    let channel = match recorded.get("channel") {
        Some(channel) if flag(field(channel, "isPlaying")?)? => SongChannel::Playing,
        _ => SongChannel::Silent,
    };
    Ok(CustomSong {
        url: String::new(),
        volume: number(field(recorded, "volume")?)?,
        target_volume: number(field(recorded, TARGET_VOLUME)?)?,
        callback: UseTarget::Index(NO_CALLBACK),
        registered: 0.0,
        looping: false,
        channel,
        sound: SongSound::default(),
    })
}

/// Load the recorded song list.
pub(crate) fn load_songs(level: &mut Level, value: &Value) -> ReplayResult<()> {
    level.custom_songs = value
        .as_array()
        .ok_or("custom_songs")?
        .iter()
        .map(song)
        .collect::<ReplayResult<_>>()?;
    Ok(())
}

/// A recorded song with the game's volumes.
fn dump_song(song: &CustomSong, before: &Value) -> ReplayResult<Value> {
    let mut fields: Map<String, Value> = before.as_object().ok_or("a song")?.clone();
    fields.insert("volume".to_owned(), hex(song.volume));
    if fields.contains_key(TARGET_VOLUME) {
        fields.insert(TARGET_VOLUME.to_owned(), hex(song.target_volume));
    }
    Ok(Value::Object(fields))
}

/// The recorded song list with the game's volumes; each song the list
/// holds after the frame takes its recorded fields from before it, or
/// from after it for a new one.
pub(crate) fn dump_songs(level: &Level, before: &Value, after: &Value) -> ReplayResult<Value> {
    let before = before.as_array().ok_or("custom_songs")?;
    let after = after.as_array().ok_or("custom_songs")?;
    level
        .custom_songs
        .iter()
        .enumerate()
        .map(|(index, song)| {
            let recorded = before
                .get(index)
                .or_else(|| after.get(index))
                .ok_or("a song the sample does not hold")?;
            dump_song(song, recorded)
        })
        .collect::<ReplayResult<Vec<_>>>()
        .map(Value::Array)
}

/// Load the current song: `null`, `undefined`, a song of the list (by
/// `current_song_slot`) or one that has left it.
pub(crate) fn load_current_song(
    state: &mut State,
    value: &Value,
    input: &Map<String, Value>,
) -> ReplayResult<()> {
    let slot = input.get(CURRENT_SONG_SLOT).and_then(Value::as_u64);
    state.song_player.current_song = match slot {
        Some(slot) => CurrentSong::Listed(usize::try_from(slot)?),
        None if value.is_null() => CurrentSong::Null,
        None if is_undefined(value) => CurrentSong::Undefined,
        None => CurrentSong::Unlisted,
    };
    Ok(())
}

/// The current song after the frame: a listed one as the list dumps it,
/// one that left the list as recorded.
pub(crate) fn dump_current_song(
    state: &State,
    level: &Level,
    before: &Value,
    after: &Value,
) -> ReplayResult<Value> {
    Ok(match state.song_player.current_song {
        CurrentSong::Null => Value::Null,
        CurrentSong::Undefined => json!(["undefined"]),
        CurrentSong::Listed(at) => {
            let song = level
                .custom_songs
                .get(at)
                .ok_or("a current song past the list")?;
            let recorded = match before.as_object() {
                Some(_) => before,
                None => after,
            };
            dump_song(song, recorded)?
        }
        CurrentSong::Unlisted => before.clone(),
    })
}

/// `current_song_slot` after the frame.
pub(crate) fn dump_current_slot(state: &State) -> Value {
    match state.song_player.current_song {
        CurrentSong::Listed(at) => json!(at),
        CurrentSong::Null | CurrentSong::Undefined | CurrentSong::Unlisted => Value::Null,
    }
}
