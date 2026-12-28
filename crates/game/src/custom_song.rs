//! A map's songs played by a trigger: `custom_song_play` marks the song
//! as the current one and sets a page interval of 16 milliseconds that
//! first fades every song out, then sets the song's volume to full and
//! plays it once its sound is loaded. Each call has its own interval,
//! with its own song number and fading flag (the closure's variables,
//! [`SongFade`]); an interval ends when it plays its song or when the map
//! has no song left, and runs on across a level start otherwise.
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::{PageTimeout, PageTimeoutCall};
use crate::map_load::level::Level;
use crate::map_load::song::SongChannel;
use crate::site::Site;
use alloc::vec::Vec;

/// The delay of the fade's interval, in milliseconds.
pub const FADE_DELAY: f64 = 16.0;

/// The volume each song loses on a run of the fade.
const FADE_STEP: f64 = 0.02;

/// The volume a song is played at.
const FULL_VOLUME: f64 = 1.0;

/// How long a song of size 0 is waited for, in milliseconds after its
/// registration.
const LOAD_WAIT: f64 = 15000.0;

/// The global `current_song`: the song the last call of
/// `custom_song_play` named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CurrentSong {
    /// `null`, where it is declared.
    #[default]
    Null,
    /// `undefined`: the call named no song of the list.
    Undefined,
    /// The song at this place of `custom_songs`.
    Listed(usize),
    /// A song that has left `custom_songs` (the list was emptied or
    /// replaced): nothing changes it any more.
    Unlisted,
}

/// The variables of one call's interval: its closure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SongFade {
    /// The interval this closure runs in ([`PageTimeoutCall::SongFade`]).
    pub handle: u32,
    /// `id`, the song's number as the trigger gave it: `None` for
    /// `undefined` (or a method of the map element), which is no index and
    /// compares as NaN.
    pub id: Option<f64>,
    /// `fading`, `true` where it is declared: the songs are still fading
    /// out.
    pub fading: bool,
}

/// The songs' globals and the intervals of `custom_song_play`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SongPlayer {
    /// `current_song`.
    pub current_song: CurrentSong,
    /// The closures of the intervals that are set, in the order they were
    /// set.
    pub fades: Vec<SongFade>,
    /// The handle of the next interval: the page's interval id, which only
    /// its own closure holds.
    pub next_handle: u32,
}

/// `custom_songs` loses its songs (`custom_songs.length=0`, or a new empty
/// list): the current song, if it was one of them, has left the list.
pub fn forget_songs(state: &mut State) {
    if let CurrentSong::Listed(_) = state.song_player.current_song {
        state.song_player.current_song = CurrentSong::Unlisted;
    }
}

/// `custom_song_play(id)`: the song `custom_songs[id]` becomes the current
/// one and the fade's interval is set, 16 milliseconds apart, with the
/// fading flag `true`.
pub fn custom_song_play(state: &mut State, level: &Level, id: Option<f64>) {
    let listed = crate::atom::slot(id).filter(|at| level.custom_songs.get(*at).is_some());
    state.song_player.current_song = match listed {
        Some(at) => CurrentSong::Listed(at),
        None => CurrentSong::Undefined,
    };
    let handle = state.song_player.next_handle;
    state.song_player.next_handle = handle.wrapping_add(1);
    state.song_player.fades.push(SongFade {
        handle,
        id,
        fading: true,
    });
    state.main_timeline.page_timeouts.push(PageTimeout {
        call: PageTimeoutCall::SongFade(handle),
        delay: FADE_DELAY,
    });
}

/// `clearInterval(interval)` of the closure `handle`: the interval is
/// cleared and its closure let go.
fn clear_fade(state: &mut State, handle: u32) {
    state
        .main_timeline
        .cleared_timeouts
        .push(PageTimeoutCall::SongFade(handle));
    state.song_player.fades.retain(|fade| fade.handle != handle);
}

/// One run of the fade's interval `handle`. With no song left the interval
/// is cleared. While fading, the global `ok` turns `true`, every song
/// above volume 0 loses 0.02 and turns it `false`, and once no song lost
/// volume the fading ends. After it, a song number of 0 or more sets that
/// song's volume to 1, stops its channel and, while its sound is not
/// loaded, waits for the next run (a sound of size 0 is reported, and
/// waited for 15 seconds after the registration); the interval is then
/// cleared. Each run that does not wait ends with the songs' volumes
/// ([`update_song_volumes`]).
///
/// # Errors
/// `None` where the original throws (a song number that names no song:
/// its `volume` is set on `undefined`), and where a loaded song is
/// played.
///
/// # Incomplete
/// The playing of a loaded song (`sound.play`, its channel and the
/// listener that runs its callback trigger when it ends) is not
/// translated: a song's sound is loaded only by a request this crate does
/// not complete, so its `bytesLoaded` stays 0. The report of a sound of
/// size 0 with `enable_level_logic_errors` (a chat line with the error's
/// stack) stops.
pub fn fade_tick(
    state: &mut State,
    level: &mut Level,
    events: &mut Events,
    handle: u32,
    clock: &mut dyn FnMut() -> f64,
) -> Option<()> {
    let fade = *state
        .song_player
        .fades
        .iter()
        .find(|fade| fade.handle == handle)?;
    if level.custom_songs.is_empty() {
        clear_fade(state, handle);
        return Some(());
    }
    if fade.fading {
        state.ok = true;
        for song in &mut level.custom_songs {
            if song.volume > 0.0 {
                song.volume -= FADE_STEP;
                state.ok = false;
            }
        }
        if state.ok {
            set_fading(state, handle, false);
        }
    } else {
        let is_number = fade.id.is_some_and(|id| id >= 0.0);
        if is_number {
            let Some(at) = crate::atom::slot(fade.id) else {
                return crate::thrown::throw(state, Site::FadeTick1);
            };
            let Some(song) = level.custom_songs.get_mut(at) else {
                return crate::thrown::throw(state, Site::FadeTick1);
            };
            song.volume = FULL_VOLUME;
            match song.channel {
                SongChannel::Silent => {}
                SongChannel::Playing => {
                    let index = crate::atom::index_value(at)?;
                    events.push(Event::Screen(ScreenEvent::StopCustomSong(index)));
                }
            }
            let sound = song.sound;
            let registered = song.registered;
            if sound.bytes_loaded >= sound.bytes_total {
                return None;
            }
            if sound.bytes_total == 0.0 {
                if level.enable_level_logic_errors {
                    return None;
                }
                events.push(Event::SongSizeZero);
            }
            let is_waiting = sound.bytes_total != 0.0 || clock() < registered + LOAD_WAIT;
            if is_waiting {
                return Some(());
            }
        }
        clear_fade(state, handle);
    }
    update_song_volumes(state, level, events);
    Some(())
}

/// The fading flag of the closure `handle`.
fn set_fading(state: &mut State, handle: u32, fading: bool) {
    for fade in &mut state.song_player.fades {
        if fade.handle == handle {
            fade.fading = fading;
        }
    }
}

/// `update_song_volumes`: each song whose channel has a `soundTransform`
/// (a playing one) takes its volume times `CUSTOM_MUSIC_VOLUME` times its
/// target volume ([`ScreenEvent::CustomSongVolume`]; sound only). A
/// channel that plays nothing has none.
pub fn update_song_volumes(state: &State, level: &Level, events: &mut Events) {
    let mut index = 0.0;
    for song in &level.custom_songs {
        match song.channel {
            SongChannel::Silent => {}
            SongChannel::Playing => {
                let volume = song.volume * state.sound_mix.custom_music_volume * song.target_volume;
                events.push(Event::Screen(ScreenEvent::CustomSongVolume(index, volume)));
            }
        }
        index += 1.0;
    }
}
