//! The second pass's `song` element and the song register
//! `custom_song_register` it calls. The sound itself is fetched and
//! played outside the simulation: the requests are
//! [`MapEvent::SongRequest`]s.
use crate::contact::{State, js_max, js_min};
use crate::map_load::LoadError;
use crate::map_load::attributes::Attributes;
use crate::map_load::events::MapEvent;
use crate::map_load::first_pass::push_synonym;
use crate::map_load::level::{Level, MapText};
use crate::map_load::uid::decode_uid;
use crate::number_text::number_to_string;
use crate::region::UseTarget;
use crate::site::Site;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// A registered song, an element of `custom_songs`.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomSong {
    /// `url`, with `http://` made `https://`.
    pub url: String,
    /// `volume`: the current volume, 0 at first.
    pub volume: f64,
    /// `target_volume`: the volume the song rises to, from 0 to 2.
    pub target_volume: f64,
    /// `callback`: the trigger to run when the song ends, -1 for none.
    pub callback: UseTarget,
    /// `registered`: `getTimer()` when it was registered.
    pub registered: f64,
    /// `loop`.
    pub looping: bool,
    /// `channel`: a `new SoundChannel()` from the registration on, which
    /// plays nothing, until the song plays.
    pub channel: SongChannel,
    /// `sound`: a `new Sound()`, whose `bytesLoaded` is 0 and whose
    /// `bytesTotal` is one; a song of Newgrounds gets its audio object
    /// when the request completes, which is outside the simulation and
    /// not translated.
    pub sound: SongSound,
}

/// A song's `channel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SongChannel {
    /// `new SoundChannel()`: its `stop` does nothing and it has no
    /// `soundTransform`.
    Silent,
    /// The channel the song's audio plays on.
    Playing,
}

/// A song's `sound`: how much of it is loaded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SongSound {
    /// `bytesLoaded`.
    pub bytes_loaded: f64,
    /// `bytesTotal`.
    pub bytes_total: f64,
}

impl Default for SongSound {
    fn default() -> Self {
        Self {
            bytes_loaded: NEW_SOUND_BYTES.0,
            bytes_total: NEW_SOUND_BYTES.1,
        }
    }
}

/// `bytesLoaded` and `bytesTotal` of a `new Sound()`.
const NEW_SOUND_BYTES: (f64, f64) = (0.0, 1.0);

/// The most songs a map can hold.
const MAX_SONGS: usize = 8;

/// The bounds of a song's volume.
const VOLUME_BOUNDS: (f64, f64) = (0.0, 2.0);

/// The scheme replaced in a song's address, and its replacement.
const SCHEMES: (&str, &str) = ("http://", "https://");

/// The address that means no song.
const NO_SONG: &str = "0";

/// The prefix of a song of the Free Music Archive.
const FREE_MUSIC_ARCHIVE: &str = "https://freemusicarchive.org";

/// The prefix of a song of Newgrounds.
const NEWGROUNDS: &str = "https://www.newgrounds.com/audio/";

/// The separator of the parts of a Newgrounds address.
const PATH_SEPARATOR: char = '/';

/// The cache address a Newgrounds song is verified through, then the
/// separator before the random number that defeats caching.
const NEWGROUNDS_CACHE: (&str, &str) = (
    "https://www.plazmaburst2.com/msong_cache.php?verify=1&resource=newgrounds&song_id=",
    "&",
);

/// A `song` element: its uid names the next song, then the song is
/// registered.
///
/// # Errors
/// As `push_synonym`, [`decode_uid`] and [`custom_song_register`].
pub(crate) fn add_song(
    state: &mut State,
    level: &mut Level,
    attributes: &Attributes,
    date_now: &mut dyn FnMut() -> f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let count = u32::try_from(level.custom_songs.len()).unwrap_or(u32::MAX);
    push_synonym(level, &attributes.get("uid"), f64::from(count))?;
    let url = attributes.get("url");
    let volume = attributes.float("volume");
    let looping = attributes.is("loop", "true");
    let callback = decode_uid(level, &attributes.get("callback"), Site::AddSong)?;
    custom_song_register(
        state,
        level,
        (&url, volume, looping, callback),
        date_now,
        events,
    )
}

/// `custom_song_register(url, volume, loop, callback)`: add a song to
/// `custom_songs` and request it from its source.
///
/// The request of each source and its completion handler run
/// outside the loader: they are [`MapEvent::SongRequest`]s.
/// `make_loader` makes a `URLLoader`, whose `load` does not throw.
///
/// # Errors
/// [`LoadError::Thrown`] where the address has no `split` (723), the map
/// already has eight songs (728), or the address is of no known source
/// (869); [`LoadError::Unrepresentable`] where no random draw is left.
fn custom_song_register(
    state: &mut State,
    level: &mut Level,
    (url, volume, looping, callback): (&MapText, f64, bool, UseTarget),
    date_now: &mut dyn FnMut() -> f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let MapText::Text(url) = url else {
        return Err(LoadError::Thrown(Site::CustomSongRegister1));
    };
    let (insecure, secure) = SCHEMES;
    let url = url.split(insecure).collect::<Vec<_>>().join(secure);
    if level.custom_songs.len() >= MAX_SONGS {
        return Err(LoadError::Thrown(Site::CustomSongRegister2));
    }
    let (lowest, highest) = VOLUME_BOUNDS;
    let is_callback = callback != UseTarget::Index(-1.0);
    let callback = if is_callback {
        callback
    } else {
        UseTarget::Index(-1.0)
    };
    let song = CustomSong {
        url: url.clone(),
        volume: 0.0,
        target_volume: js_max(lowest, js_min(highest, volume)),
        callback,
        registered: date_now(),
        looping,
        channel: SongChannel::Silent,
        sound: SongSound::default(),
    };
    if url.is_empty() || url == NO_SONG {
    } else if url.starts_with(FREE_MUSIC_ARCHIVE) {
        events.push(MapEvent::SongRequest(url));
    } else if url.starts_with(NEWGROUNDS) {
        let last = url.rsplit(PATH_SEPARATOR).next().unwrap_or_default();
        let draw = state
            .random()
            .ok_or(LoadError::Unrepresentable(Site::CustomSongRegister3))?;
        let (cache, separator) = NEWGROUNDS_CACHE;
        let request = format!("{cache}{last}{separator}{}", number_to_string(draw));
        events.push(MapEvent::SongRequest(request));
    } else {
        return Err(LoadError::Thrown(Site::CustomSongRegister4));
    }
    level.custom_songs.push(song);
    Ok(())
}
