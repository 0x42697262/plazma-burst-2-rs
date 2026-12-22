//! The second pass's `song` element and the song register `$TepоA` it
//! calls. The sound itself is fetched and played outside the
//! simulation: the requests are [`MapEvent::SongRequest`]s.
use crate::contact::{State, js_max, js_min};
use crate::map_load::LoadError;
use crate::map_load::attributes::Attributes;
use crate::map_load::events::MapEvent;
use crate::map_load::first_pass::push_synonym;
use crate::map_load::level::{Level, MapText};
use crate::map_load::uid::decode_uid;
use crate::number_text::number_to_string;
use crate::region::UseTarget;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// A registered song, an element of `custom_songs` (`$peс1e`).
#[derive(Debug, Clone, PartialEq)]
pub struct CustomSong {
    /// `url`, with `http://` made `https://`.
    pub url: String,
    /// `volume`: the current volume, 0 at first.
    pub volume: f64,
    /// `$0ooОT`: the volume the song rises to, from 0 to 2.
    pub target_volume: f64,
    /// `callback`: the trigger to run when the song ends, -1 for none.
    pub callback: UseTarget,
    /// `$еII1H`: `getTimer()` when it was registered.
    pub registered: f64,
    /// `loop`.
    pub looping: bool,
    /// The song has a `channel`: set when it starts playing
    /// (frame2.js:940), absent (`undefined`) until then.
    pub has_channel: bool,
}

/// The most songs a map can hold.
///
/// Original: literal in `$TepоA`, game/scripts/frame2.js:727–727
const MAX_SONGS: usize = 8;

/// The bounds of a song's volume.
///
/// Original: literals in `$TepоA`, game/scripts/frame2.js:734–734
const VOLUME_BOUNDS: (f64, f64) = (0.0, 2.0);

/// The scheme replaced in a song's address, and its replacement.
///
/// Original: literals in `$eсрс` and `$lроТ`, game/scripts/frame2.js:723–723
const SCHEMES: (&str, &str) = ("http://", "https://");

/// The address that means no song.
///
/// Original: literal in `$MpoО`, game/scripts/frame2.js:745–745
const NO_SONG: &str = "0";

/// The prefix of a song of the Free Music Archive.
///
/// Original: literal in `$0Арl`, game/scripts/frame2.js:750–750
const FREE_MUSIC_ARCHIVE: &str = "https://freemusicarchive.org";

/// The prefix of a song of Newgrounds.
///
/// Original: literal in `$cОOp`, game/scripts/frame2.js:793–793
const NEWGROUNDS: &str = "https://www.newgrounds.com/audio/";

/// The separator of the parts of a Newgrounds address.
///
/// Original: literal in `$О0l1`, game/scripts/frame2.js:795–795
const PATH_SEPARATOR: char = '/';

/// The cache address a Newgrounds song is verified through, then the
/// separator before the random number that defeats caching.
///
/// Original: literals in `$Ое0c` and `$pTpc`, game/scripts/frame2.js:800–800
const NEWGROUNDS_CACHE: (&str, &str) = (
    "https://www.plazmaburst2.com/msong_cache.php?verify=1&resource=newgrounds&song_id=",
    "&",
);

/// A `song` element: its uid names the next song, then the song is
/// registered.
///
/// # Errors
/// As `push_synonym`, [`decode_uid`] and [`custom_song_register`].
///
/// Original: `$ееААT`, game/scripts/frame2.js:11943–11947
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
    let callback = decode_uid(level, &attributes.get("callback"), 11946)?;
    custom_song_register(
        state,
        level,
        (&url, volume, looping, callback),
        date_now,
        events,
    )
}

/// `$TepоA(url, volume, loop, callback)`: add a song to `custom_songs`
/// and request it from its source.
///
/// The request of each source and its completion handler (752–790,
/// 804–866) run outside the loader: they are
/// [`MapEvent::SongRequest`]s. `$рHТpМ` makes a `URLLoader`, whose
/// `load` does not throw.
///
/// # Errors
/// [`LoadError::Thrown`] where the address has no `split` (723), the map
/// already has eight songs (728), or the address is of no known source
/// (869); [`LoadError::Unrepresentable`] where no random draw is left.
///
/// Original: `$TepоA`, game/scripts/frame2.js:721–872
/// Flash: `CustomSongRegister`, `flash/pb2_re34_fla/MainTimeline.as:5400`
fn custom_song_register(
    state: &mut State,
    level: &mut Level,
    (url, volume, looping, callback): (&MapText, f64, bool, UseTarget),
    date_now: &mut dyn FnMut() -> f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let MapText::Text(url) = url else {
        return Err(LoadError::Thrown(723));
    };
    let (insecure, secure) = SCHEMES;
    let url = url.split(insecure).collect::<Vec<_>>().join(secure);
    if level.custom_songs.len() >= MAX_SONGS {
        return Err(LoadError::Thrown(728));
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
        has_channel: false,
    };
    if url.is_empty() || url == NO_SONG {
    } else if url.starts_with(FREE_MUSIC_ARCHIVE) {
        events.push(MapEvent::SongRequest(url));
    } else if url.starts_with(NEWGROUNDS) {
        let last = url.rsplit(PATH_SEPARATOR).next().unwrap_or_default();
        let draw = state.random().ok_or(LoadError::Unrepresentable(800))?;
        let (cache, separator) = NEWGROUNDS_CACHE;
        let request = format!("{cache}{last}{separator}{}", number_to_string(draw));
        events.push(MapEvent::SongRequest(request));
    } else {
        return Err(LoadError::Thrown(869));
    }
    level.custom_songs.push(song);
    Ok(())
}
