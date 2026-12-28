//! The fade interval of `custom_song_play` ([`pb2_game::custom_song`]) on
//! hand-built songs, and its schedule on the page: the branches the
//! songs maps (target/logic-whole1) cannot reach, a loaded sound and a
//! sound of size 0, and the times a late run leaves.
#![cfg(feature = "physics")]

use pb2_game::contact::{Event, Events, State};
use pb2_game::custom_song::{CurrentSong, FADE_DELAY, custom_song_play, fade_tick};
use pb2_game::main_timeline::PageTimeoutCall;
use pb2_game::map_load::level::Level;
use pb2_game::map_load::song::{CustomSong, SongChannel, SongSound};
use pb2_game::page::{Game, Page, PageHost, PendingTimeout};
use pb2_game::region::UseTarget;

/// A song with no address, at `volume`.
fn song(volume: f64) -> CustomSong {
    CustomSong {
        url: String::new(),
        volume,
        target_volume: 1.0,
        callback: UseTarget::Index(-1.0),
        registered: 0.0,
        looping: false,
        channel: SongChannel::Silent,
        sound: SongSound::default(),
    }
}

/// A level with songs at these volumes.
fn level(volumes: &[f64]) -> Level {
    Level {
        custom_songs: volumes.iter().copied().map(song).collect(),
        ..Level::default()
    }
}

/// Play song `id` and run its interval `runs` times; the last run's
/// result.
fn run(state: &mut State, level: &mut Level, id: Option<f64>, runs: usize) -> Option<()> {
    custom_song_play(state, level, id);
    let handle = state.song_player.fades.last().map(|fade| fade.handle)?;
    let mut result = Some(());
    for _ in 0..runs {
        result = fade_tick(state, level, &mut Events::default(), handle, &mut || 0.0);
    }
    result
}

/// While fading, every song above 0 loses 0.02 and `ok` turns `false`;
/// the fading ends on the first run where none did.
#[test]
fn the_fade_lowers_every_song_until_none_is_heard() {
    let mut state = State::default();
    let mut level = level(&[0.03, 0.0]);
    custom_song_play(&mut state, &level, Some(1.0));
    assert_eq!(state.song_player.current_song, CurrentSong::Listed(1));
    let handle = state.song_player.fades.first().map(|fade| fade.handle);
    let handle = handle.unwrap_or_default();
    let tick = |state: &mut State, level: &mut Level| {
        fade_tick(state, level, &mut Events::default(), handle, &mut || 0.0)
    };
    assert_eq!(tick(&mut state, &mut level), Some(()));
    assert!(!state.ok);
    assert_eq!(
        level.custom_songs.first().map(|song| song.volume),
        Some(0.03 - 0.02)
    );
    assert_eq!(tick(&mut state, &mut level), Some(()));
    assert_eq!(tick(&mut state, &mut level), Some(()));
    assert!(state.ok);
    assert!(state.song_player.fades.iter().all(|fade| !fade.fading));
    assert_eq!(tick(&mut state, &mut level), Some(()));
    assert_eq!(level.custom_songs.get(1).map(|song| song.volume), Some(1.0));
    assert_eq!(
        state.song_player.fades.len(),
        1,
        "a song not loaded is waited for"
    );
}

/// A song number below 0 ends the interval after the fade; one that names
/// no song throws; with no song left the interval ends at once.
#[test]
fn the_interval_ends_or_throws_as_its_number_says() {
    let mut state = State::default();
    let mut songs = level(&[0.0]);
    assert_eq!(run(&mut state, &mut songs, Some(-1.0), 2), Some(()));
    assert!(state.song_player.fades.is_empty());
    assert_eq!(
        state.main_timeline.cleared_timeouts.last(),
        Some(&PageTimeoutCall::SongFade(0))
    );
    assert_eq!(run(&mut state, &mut songs, Some(7.0), 2), None);
    assert!(state.exception.is_some());
    assert_eq!(state.song_player.current_song, CurrentSong::Undefined);
    let mut state = State::default();
    assert_eq!(run(&mut state, &mut level(&[]), Some(0.0), 1), Some(()));
    assert!(state.song_player.fades.is_empty());
}

/// A loaded sound would play, which stops; a sound of size 0 is reported
/// and waited for 15 seconds after its registration, then the interval
/// ends.
#[test]
fn a_loaded_sound_stops_and_one_of_size_zero_is_reported() {
    let mut state = State::default();
    let mut loaded = level(&[0.0]);
    if let Some(found) = loaded.custom_songs.first_mut() {
        found.sound.bytes_loaded = 1.0;
    }
    assert_eq!(run(&mut state, &mut loaded, Some(0.0), 2), None);
    assert!(state.exception.is_none());
    let mut state = State::default();
    let mut empty = level(&[0.0]);
    if let Some(found) = empty.custom_songs.first_mut() {
        found.sound.bytes_total = 0.0;
        found.sound.bytes_loaded = -1.0;
    }
    custom_song_play(&mut state, &empty, Some(0.0));
    let mut events = Events::default();
    let mut clock = || 20_000.0;
    let handle = 0;
    fade_tick(&mut state, &mut empty, &mut events, handle, &mut clock);
    assert_eq!(
        fade_tick(&mut state, &mut empty, &mut events, handle, &mut clock),
        Some(())
    );
    assert!(events.0.contains(&Event::SongSizeZero));
    assert!(state.song_player.fades.is_empty());
}

/// A host whose timer clock is `now`.
#[derive(Debug, Default)]
struct TimerHost {
    now: f64,
}

impl PageHost for TimerHost {
    fn date_now(&mut self) -> f64 {
        self.now
    }

    fn timer_now(&mut self) -> f64 {
        self.now
    }

    fn supply(&mut self, _state: &mut State) {}

    fn frame_handler_starts(&mut self, _game: &Game) {}

    fn frame_handler_ended(&mut self, _events: Events) {}

    fn draw(&mut self, _game: &Game, _time: f64) {}
}

/// An interval run 5 milliseconds late is due again 16 milliseconds after
/// the time it was due, not after the late run.
#[test]
fn a_late_run_keeps_the_interval_on_its_times() -> Result<(), String> {
    let mut page = Page::default();
    page.game.level = level(&[0.0]);
    custom_song_play(&mut page.game.state, &page.game.level, Some(0.0));
    let mut host = TimerHost { now: 100.0 };
    page.game.take_timeouts(&mut host);
    let due = page.game.timeouts.first().map(|pending| pending.due);
    assert_eq!(due, Some(100.0 + FADE_DELAY));
    host.now = 121.0;
    page.run_page_timeouts(121.0, &mut host)
        .map_err(|stop| format!("{stop:?}"))?;
    let next: Vec<PendingTimeout> = page.game.timeouts.clone();
    assert_eq!(next.len(), 1);
    assert_eq!(next.first().map(|pending| pending.due), Some(132.0));
    Ok(())
}
