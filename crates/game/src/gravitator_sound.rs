//! `update_gravitator_vol`: the looping sounds of a level. The gravitator
//! decorations near the screen set the gravitator hum's stereo volume
//! through the globals `xx`, `yy`, `xx2` and `yy2`; enemies hunting or near
//! the local player raise the music, which the wind and the base ambience
//! make room for. The sound channels are events; the globals the function
//! leaves (`xx`, `yy`, `xx2`, `yy2`, `smod`, `smod2`, `ok`, `ok2`, `i`,
//! `i3` and the music's) are state.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State};
use crate::explosion::dist3_dm;
use crate::map_load::level::Level;
use crate::physics::dist2_d;
use crate::script_value::UNDEFINED_NUMBER;

/// Frame of the main timeline labeled `gaming`, `startup` and
/// `name_prompt`.
const FRAMES: (f64, f64, f64) = (18.0, 1.0, 3.0);

/// Offsets of the two ears from the screen's corner: the middle 400, the
/// ears 300 to either side, the height 200.
const EARS: (f64, f64, f64) = (400.0, 300.0, 200.0);

/// Share of each decoration's loudness in an ear, and what it adds to the
/// crossed channels.
const DECOR_SHARE: (f64, f64) = (0.5, 0.0);

/// Loudness below which every channel is silenced.
const QUIET: f64 = 0.1;

/// Loudest volume of a channel.
const LOUDEST: f64 = 1.0;

/// `hunt` of a character hunting no one.
const NO_HUNT: f64 = -1.0;

/// Distance within which an enemy makes the music play.
const NEAR_ENEMY: f64 = 400.0;

/// Ticks of calm after which the music fades, and its fade per tick.
const CALM: (f64, f64) = (100.0, 0.01);

/// The music's rise while hunted, the share of the full volume it rises
/// to otherwise, and that rise.
const MUSIC_RISE: (f64, f64, f64) = (0.04, 0.4, 0.02);

/// Height above the local player's position at which the wind tests the
/// backgrounds, and the wind's step.
const WIND: (f64, f64) = (41.0, 0.1);

/// The wind's bounds.
const WIND_BOUNDS: (f64, f64) = (1.0, 0.0);

/// `fx_volume` and `music_volume` where they are declared.
const VOLUMES: (f64, f64) = (0.5, 0.5);

/// `CUSTOM_MUSIC_VOLUME` where it is declared.
const CUSTOM_MUSIC_VOLUME: f64 = 0.5;

/// A channel's `volume` at the function's end.
const FULL_VOLUME: f64 = 1.0;

/// The looping sounds of a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopSound {
    /// The gravitator hum `gravitator2` on `gravitatorch`.
    Gravitator,
    /// The music `gameplay_song` on `musch`.
    Music,
    /// The wind `am_wind` on `wind_channel`.
    AmbientWind,
    /// The base ambience `am_base` on `base_channel`.
    AmbientBase,
    /// The menu song `main_song` on `main_song_ch`.
    MainSong,
}

/// A `SoundTransform`: the stereo mix and volume of a channel.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SoundTransform {
    /// `leftToLeft`.
    pub left_to_left: f64,
    /// `leftToRight`.
    pub left_to_right: f64,
    /// `rightToRight`.
    pub right_to_right: f64,
    /// `rightToLeft`.
    pub right_to_left: f64,
    /// `volume`.
    pub volume: f64,
}

impl SoundTransform {
    /// `new SoundTransform(volume)`: the plain stereo mix at `volume`
    /// (`SoundTransform`).
    #[must_use]
    pub fn new(volume: f64) -> Self {
        Self {
            left_to_left: 1.0,
            left_to_right: 0.0,
            right_to_right: 1.0,
            right_to_left: 0.0,
            volume,
        }
    }
}

/// What happens to a looping sound's channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoopSoundAction {
    /// `stop()`.
    Stop,
    /// `play(0,0,transform)` with the listener that loops it.
    Play(SoundTransform),
    /// `soundTransform=transform`.
    Mix(SoundTransform),
    /// Unlooped playback ended and disposed its channel and callback.
    Ended,
}

/// The sound globals `update_gravitator_vol` keeps.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Each flag is a global of the original"
)]
pub struct SoundMix {
    /// Sound is on, `nonmute`: `true` unless a channel could not be
    /// made.
    pub nonmute: bool,
    /// The transform of the slot `last_channel`, `vol3d[last_channel]`,
    /// holds the update callback of a sound whose volume was not finite,
    /// with that volume: every later change of the transform throws, so
    /// every later `play_sound` and `play_sound_full` throws on it and
    /// `last_channel` never moves on ([`crate::positioned_sound`]). Not an
    /// original global: the state of the object `vol3d[last_channel]`.
    pub stranded_callback: bool,
    /// `grav_working`, `true` where it is declared.
    pub grav_working: bool,
    /// `mus_working`, `true`.
    pub mus_working: bool,
    /// `am_base_working`, `true`.
    pub am_base_working: bool,
    /// `am_wind_working`, `true`.
    pub am_wind_working: bool,
    /// `main_song_working`, `true`.
    pub main_song_working: bool,
    /// `gravitatorch` holds a channel: a new channel where it is
    /// declared, `null` where `play` returns none.
    pub has_gravitator_channel: bool,
    /// `musch` holds a channel: a new channel.
    pub has_music_channel: bool,
    /// `gravitator_transform`, `new SoundTransform(0)`.
    pub gravitator_transform: SoundTransform,
    /// `mus_transform`.
    pub mus_transform: SoundTransform,
    /// `am_base_transform`.
    pub am_base_transform: SoundTransform,
    /// `am_wind_transform`.
    pub am_wind_transform: SoundTransform,
    /// `main_song_transform`.
    pub main_song_transform: SoundTransform,
    /// `smod`: the left ear's loudness of the last decoration;
    /// `undefined` (`None`) until the first, as it is never declared.
    pub smod: Option<f64>,
    /// `smod2`: the right ear's, `undefined` until the first.
    pub smod2: Option<f64>,
    /// `vol.volume` (`volume`, `new SoundTransform(fx_volume)`).
    pub master_volume: f64,
    /// The setting `fx_volume`, 0.5.
    pub fx_volume: f64,
    /// The setting `music_volume`, 0.5.
    pub music_volume: f64,
    /// `no_wind`: the map has no wind, `false`, set by the map.
    pub no_wind: bool,
    /// `wind_base`, 0.
    pub wind_base: f64,
    /// `main_song_started`: when the menu song last started, never
    /// declared.
    pub main_song_started: Option<f64>,
    /// `vol2.volume` (`volume`, `new SoundTransform(music_volume)`),
    /// the music's transform; sound only.
    pub vol2_volume: f64,
    /// `vol2_custom.volume` (`volume`,
    /// `new SoundTransform(CUSTOM_MUSIC_VOLUME)`); sound only.
    pub vol2_custom_volume: f64,
    /// The setting `CUSTOM_MUSIC_VOLUME`, 0.5.
    pub custom_music_volume: f64,
}

impl Default for SoundMix {
    fn default() -> Self {
        let (fx_volume, music_volume) = VOLUMES;
        Self {
            nonmute: true,
            stranded_callback: false,
            grav_working: true,
            mus_working: true,
            am_base_working: true,
            am_wind_working: true,
            main_song_working: true,
            has_gravitator_channel: true,
            has_music_channel: true,
            gravitator_transform: SoundTransform::new(0.0),
            mus_transform: SoundTransform::new(0.0),
            am_base_transform: SoundTransform::new(0.0),
            am_wind_transform: SoundTransform::new(0.0),
            main_song_transform: SoundTransform::new(0.0),
            smod: None,
            smod2: None,
            master_volume: fx_volume,
            fx_volume,
            music_volume,
            no_wind: false,
            wind_base: 0.0,
            main_song_started: None,
            vol2_volume: music_volume,
            vol2_custom_volume: CUSTOM_MUSIC_VOLUME,
            custom_music_volume: CUSTOM_MUSIC_VOLUME,
        }
    }
}

/// `zero_one`: `value` held within 0 and 1.
#[must_use]
pub fn zero_one(value: f64) -> f64 {
    if value > 1.0 {
        return 1.0;
    }
    if value < 0.0 {
        return 0.0;
    }
    value
}

/// `menu_song_allowed`: the main timeline is past the start and the name
/// prompt, so the menu song may play.
#[expect(clippy::float_cmp, reason = "The original compares with `!==`")]
fn menu_song_allowed(state: &State) -> bool {
    let (_, startup, name_prompt) = FRAMES;
    state.main_timeline_frame != name_prompt && state.main_timeline_frame != startup
}

/// `trace_bg`: a background holds the point; the loop variable is the
/// global `i3`.
pub fn trace_bg(state: &mut State, level: &Level, horizontal: f64, vertical: f64) -> Option<bool> {
    state.i3 = 0.0;
    while state.i3 < level.backgrounds_total {
        let background = level.backgrounds.get(slot(state.i3)?);
        let (left, top, width, height) = background.map_or(
            (
                UNDEFINED_NUMBER,
                UNDEFINED_NUMBER,
                UNDEFINED_NUMBER,
                UNDEFINED_NUMBER,
            ),
            |found| (found.horizontal, found.vertical, found.width, found.height),
        );
        if horizontal >= left
            && horizontal <= left + width
            && vertical >= top
            && vertical <= top + height
        {
            return Some(true);
        }
        state.i3 += 1.0;
    }
    Some(false)
}

/// Mix the looping sounds for this frame. `clock` is `getTimer()`. `None`
/// where the original throws: the local player's slot is missing while
/// the characters are not empty.
#[expect(clippy::float_cmp, reason = "The original compares with `==`")]
pub fn update_gravitator_vol(
    state: &mut State,
    world: &World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if !state.sound_mix.nonmute {
        return Some(());
    }
    if state.sound_mix.grav_working {
        mix_gravitator(state, level, events)?;
    } else {
        restart_gravitator(state, events);
    }
    let is_level = state.main_timeline_frame == FRAMES.0;
    let mix = &state.sound_mix;
    if mix.mus_working && mix.am_wind_working && mix.am_base_working && mix.main_song_working {
        if is_level {
            mix_level(state, world, level)?;
        } else {
            mix_menu(state, events, clock);
        }
        apply_mixes(state, events);
    } else {
        restart_loops(state, events);
    }
    let mix = &mut state.sound_mix;
    mix.gravitator_transform.volume = FULL_VOLUME;
    mix.am_base_transform.volume = FULL_VOLUME;
    mix.am_wind_transform.volume = FULL_VOLUME;
    mix.main_song_transform.volume = FULL_VOLUME;
    mix.mus_transform.volume = FULL_VOLUME;
    Some(())
}

/// The gravitator hum's mix from the decorations around the screen.
#[expect(clippy::float_cmp, reason = "The original compares with `==`")]
fn mix_gravitator(state: &mut State, level: &Level, events: &mut Events) -> Option<()> {
    state.xx = 0.0;
    state.yy = 0.0;
    state.xx2 = 0.0;
    state.yy2 = 0.0;
    if state.main_timeline_frame == FRAMES.0 {
        let (middle, ear, height) = EARS;
        let (share, crossed) = DECOR_SHARE;
        for &at in &level.gravitator_decors {
            let decor = level.decors.get(at)?;
            let (horizontal, vertical) = (decor.position_horizontal, decor.position_vertical);
            let on_screen_horizontal = horizontal * state.game_scale + state.game_horizontal;
            let on_screen_vertical = vertical * state.game_scale + state.game_vertical - height;
            let left = state.dist_to_face
                / dist3_dm(
                    on_screen_horizontal - middle - ear,
                    on_screen_vertical,
                    state.dist_to_face,
                );
            state.sound_mix.smod = Some(left);
            let right = state.dist_to_face
                / dist3_dm(
                    on_screen_horizontal - middle + ear,
                    on_screen_vertical,
                    state.dist_to_face,
                );
            state.sound_mix.smod2 = Some(right);
            state.xx += right * share;
            state.yy += crossed;
            state.xx2 += left * share;
            state.yy2 += crossed;
        }
    }
    if state.xx < QUIET && state.xx2 < QUIET && state.yy < QUIET && state.yy2 < QUIET {
        state.xx = 0.0;
        state.xx2 = 0.0;
        state.yy = 0.0;
        state.yy2 = 0.0;
    }
    state.xx *= zero_one(1.0 - state.darkness_alpha) * state.sound_mix.master_volume;
    state.xx2 *= zero_one(1.0 - state.darkness_alpha) * state.sound_mix.master_volume;
    state.yy *= zero_one(1.0 - state.darkness_alpha) * state.sound_mix.master_volume;
    state.yy2 *= zero_one(1.0 - state.darkness_alpha) * state.sound_mix.master_volume;
    if state.xx > LOUDEST {
        state.xx = LOUDEST;
    }
    if state.xx2 > LOUDEST {
        state.xx2 = LOUDEST;
    }
    if state.yy > LOUDEST {
        state.yy = LOUDEST;
    }
    if state.yy2 > LOUDEST {
        state.yy2 = LOUDEST;
    }
    let transform = &mut state.sound_mix.gravitator_transform;
    transform.left_to_left = state.xx;
    transform.left_to_right = state.yy;
    transform.right_to_right = state.xx2;
    transform.right_to_left = state.yy2;
    events.push(Event::LoopSound(
        LoopSound::Gravitator,
        LoopSoundAction::Mix(*transform),
    ));
    Some(())
}

/// The frame labels of the gravitator decorations: `antigravity`,
/// `antigravity_left`, `antigravity_right`, `doomwrath_rapier_active`,
/// `doomwrath_rapier_active2`, `falkok_ship3` and `falkok_ship6`.
const GRAVITATOR_LABELS: [&str; 7] = [
    "antigravity",
    "antigravity_left",
    "antigravity_right",
    "doomwrath_rapier_active",
    "doomwrath_rapier_active2",
    "falkok_ship3",
    "falkok_ship6",
];

/// After a frame change of decoration `at` (its clip's
/// `afterFrameChange`): on a gravitator frame it joins the set
/// [`Level::gravitator_decors`] unless it is in it, on any other frame it
/// leaves it. The clip's flag `frame_logic_running`, which the original
/// tests, is whether it is in the set: only the set's `clear` at a level
/// start leaves a flag set, on a clip of the level before.
pub(crate) fn follow_gravitator_frame(level: &mut Level, at: usize) {
    let Some(decor) = level.decors.get(at) else {
        return;
    };
    let is_member = level.gravitator_decors.contains(&at);
    if GRAVITATOR_LABELS.contains(&decor.label.as_str()) {
        if !is_member {
            level.gravitator_decors.push(at);
        }
    } else if is_member {
        level.gravitator_decors.retain(|member| *member != at);
    }
}

/// The library's sounds of the looping channels.
struct LoopSounds {
    /// The gravitator hum.
    gravitator: &'static str,
    /// The music.
    music: &'static str,
    /// The wind.
    wind: &'static str,
    /// The base ambience.
    base: &'static str,
    /// The menu song.
    main_song: &'static str,
}

/// The sounds of the looping channels, the classes of their sources.
const LOOP_SOUNDS: LoopSounds = LoopSounds {
    gravitator: "gravitator2",
    music: "gameplay_song",
    wind: "am_wind",
    base: "am_base",
    main_song: "main_song",
};

/// A stopped gravitator hum plays again, where its sound plays
/// ([`crate::sound_library::SoundLibrary::plays`]).
fn restart_gravitator(state: &mut State, events: &mut Events) {
    let plays = state.sound_library.plays(LOOP_SOUNDS.gravitator);
    let mix = &mut state.sound_mix;
    if mix.has_gravitator_channel {
        events.push(Event::LoopSound(
            LoopSound::Gravitator,
            LoopSoundAction::Stop,
        ));
    }
    events.push(Event::LoopSound(
        LoopSound::Gravitator,
        LoopSoundAction::Play(mix.gravitator_transform),
    ));
    mix.has_gravitator_channel = plays;
    if mix.has_gravitator_channel {
        mix.grav_working = true;
    }
}

/// In a level: the music rises with danger, the wind follows the open
/// sky, and the menu song is silent.
fn mix_level(state: &mut State, world: &World, level: &mut Level) -> Option<()> {
    sense_danger(state, world)?;
    pace_music(state, level);
    let darkness = state.darkness_alpha;
    let current = level.cur_music_volume;
    let transform = &mut state.sound_mix.mus_transform;
    transform.left_to_left = current * (1.0 - darkness);
    transform.left_to_right = 0.0;
    transform.right_to_right = current * (1.0 - darkness);
    transform.right_to_left = 0.0;
    let is_open = !state.sound_mix.no_wind
        && (world.mens.is_empty() || {
            let me = world.mens.get(slot(state.mp_myid)?)?;
            let (above, _) = WIND;
            trace_bg(
                state,
                level,
                me.position_horizontal,
                me.position_vertical - above,
            )?
        });
    let (_, step) = WIND;
    if is_open {
        state.sound_mix.wind_base += step;
    } else {
        state.sound_mix.wind_base -= step;
    }
    let (most, least) = WIND_BOUNDS;
    if state.sound_mix.wind_base > most {
        state.sound_mix.wind_base = most;
    }
    if state.sound_mix.wind_base < least {
        state.sound_mix.wind_base = least;
    }
    mix_ambience(state, level.cur_music_volume);
    let silent = &mut state.sound_mix.main_song_transform;
    silent.left_to_left = 0.0;
    silent.left_to_right = 0.0;
    silent.right_to_right = 0.0;
    silent.right_to_left = 0.0;
    Some(())
}

/// The music's cool-down and volume.
fn pace_music(state: &State, level: &mut Level) {
    let (calm, fade) = CALM;
    let (hunted_rise, quiet_share, quiet_rise) = MUSIC_RISE;
    let music_volume = state.sound_mix.music_volume;
    if state.ok || state.ok2 {
        level.music_colddown = 0.0;
    } else if level.music_colddown < calm {
        level.music_colddown += 1.0;
    } else {
        level.cur_music_volume -= level.cur_music_volume * fade;
    }
    if level.music_colddown < calm {
        if state.ok {
            level.cur_music_volume += music_volume * hunted_rise;
        } else if level.cur_music_volume < music_volume * quiet_share {
            level.cur_music_volume += music_volume * quiet_rise;
        }
    }
    if level.cur_music_volume > music_volume {
        level.cur_music_volume = music_volume;
    }
    if level.cur_music_volume < 0.0 {
        level.cur_music_volume = 0.0;
    }
    if !level.custom_songs.is_empty() {
        level.cur_music_volume = 0.0;
    }
}

/// The wind and the base ambience share what the music leaves.
fn mix_ambience(state: &mut State, current: f64) {
    let darkness = state.darkness_alpha;
    let mix = &mut state.sound_mix;
    let wind = mix.wind_base;
    let fx = mix.fx_volume;
    if mix.music_volume > 0.0 {
        let room = 1.0 - current / mix.music_volume;
        mix.am_base_transform.left_to_left = fx * (1.0 - darkness) * room * wind;
        mix.am_base_transform.left_to_right = 0.0;
        mix.am_base_transform.right_to_right = fx * (1.0 - darkness) * room * wind;
        mix.am_base_transform.right_to_left = 0.0;
        mix.am_wind_transform.left_to_left = fx * (1.0 - darkness) * room * (1.0 - wind);
        mix.am_wind_transform.left_to_right = 0.0;
        mix.am_wind_transform.right_to_right = fx * (1.0 - darkness) * room * (1.0 - wind);
        mix.am_wind_transform.right_to_left = 0.0;
    } else {
        mix.am_base_transform.left_to_left = fx * (1.0 - darkness) * wind;
        mix.am_base_transform.left_to_right = 0.0;
        mix.am_base_transform.right_to_right = fx * (1.0 - darkness) * wind;
        mix.am_base_transform.right_to_left = 0.0;
        mix.am_wind_transform.left_to_left = fx * (1.0 - darkness) * (1.0 - wind);
        mix.am_wind_transform.left_to_right = 0.0;
        mix.am_wind_transform.right_to_right = fx * (1.0 - darkness) * (1.0 - wind);
        mix.am_wind_transform.right_to_left = 0.0;
    }
}

/// Outside a level: the level's sounds are silent and the menu song
/// plays at the music volume.
fn mix_menu(state: &mut State, events: &mut Events, clock: &mut impl FnMut() -> f64) {
    let allowed = menu_song_allowed(state);
    let main_song_plays = state.sound_library.plays(LOOP_SOUNDS.main_song);
    let mix = &mut state.sound_mix;
    for transform in [
        &mut mix.mus_transform,
        &mut mix.am_base_transform,
        &mut mix.am_wind_transform,
    ] {
        transform.left_to_left = 0.0;
        transform.left_to_right = 0.0;
        transform.right_to_right = 0.0;
        transform.right_to_left = 0.0;
    }
    if allowed && mix.main_song_transform.left_to_left == 0.0 && mix.music_volume > 0.0 {
        events.push(Event::LoopSound(LoopSound::MainSong, LoopSoundAction::Stop));
        events.push(Event::LoopSound(
            LoopSound::MainSong,
            LoopSoundAction::Play(mix.main_song_transform),
        ));
        if main_song_plays {
            mix.main_song_started = Some(clock());
        }
    }
    let music_volume = mix.music_volume;
    let transform = &mut mix.main_song_transform;
    transform.left_to_left = music_volume;
    transform.left_to_right = 0.0;
    transform.right_to_right = music_volume;
    transform.right_to_left = 0.0;
}

/// The channels take their mixes.
fn apply_mixes(state: &State, events: &mut Events) {
    let mix = &state.sound_mix;
    if mix.has_music_channel {
        events.push(Event::LoopSound(
            LoopSound::Music,
            LoopSoundAction::Mix(mix.mus_transform),
        ));
    }
    events.push(Event::LoopSound(
        LoopSound::AmbientBase,
        LoopSoundAction::Mix(mix.am_base_transform),
    ));
    events.push(Event::LoopSound(
        LoopSound::AmbientWind,
        LoopSoundAction::Mix(mix.am_wind_transform),
    ));
    events.push(Event::LoopSound(
        LoopSound::MainSong,
        LoopSoundAction::Mix(mix.main_song_transform),
    ));
}

/// A looping sound that stopped plays again; the menu song only past the
/// start and the name prompt.
fn restart_loops(state: &mut State, events: &mut Events) {
    let allowed = menu_song_allowed(state);
    let library = &state.sound_library;
    let music_plays = library.plays(LOOP_SOUNDS.music);
    let wind_plays = library.plays(LOOP_SOUNDS.wind);
    let base_plays = library.plays(LOOP_SOUNDS.base);
    let main_song_plays = library.plays(LOOP_SOUNDS.main_song);
    let mix = &mut state.sound_mix;
    if !mix.mus_working {
        if mix.has_music_channel {
            events.push(Event::LoopSound(LoopSound::Music, LoopSoundAction::Stop));
        }
        events.push(Event::LoopSound(
            LoopSound::Music,
            LoopSoundAction::Play(mix.mus_transform),
        ));
        if music_plays {
            mix.has_music_channel = true;
            mix.mus_working = true;
        }
    }
    if !mix.am_wind_working {
        events.push(Event::LoopSound(
            LoopSound::AmbientWind,
            LoopSoundAction::Stop,
        ));
        events.push(Event::LoopSound(
            LoopSound::AmbientWind,
            LoopSoundAction::Play(mix.am_wind_transform),
        ));
        if wind_plays {
            mix.am_wind_working = true;
        }
    }
    if !mix.am_base_working {
        events.push(Event::LoopSound(
            LoopSound::AmbientBase,
            LoopSoundAction::Stop,
        ));
        events.push(Event::LoopSound(
            LoopSound::AmbientBase,
            LoopSoundAction::Play(mix.am_base_transform),
        ));
        if base_plays {
            mix.am_base_working = true;
        }
    }
    if !mix.main_song_working && allowed {
        events.push(Event::LoopSound(LoopSound::MainSong, LoopSoundAction::Stop));
        events.push(Event::LoopSound(
            LoopSound::MainSong,
            LoopSoundAction::Play(mix.main_song_transform),
        ));
        if main_song_plays {
            mix.main_song_working = true;
        }
    }
}

/// Whose the music is: `ok2` when the local player hunts or an enemy is
/// near, `ok` when an enemy hunts the local player.
#[expect(clippy::float_cmp, reason = "The original compares with `==`")]
fn sense_danger(state: &mut State, world: &World) -> Option<()> {
    state.ok2 = false;
    state.ok = false;
    if !world.mens.is_empty() && world.mens.get(slot(state.mp_myid)?)?.hunt != NO_HUNT {
        state.ok2 = true;
    }
    state.loop_index = 0.0;
    while state.loop_index < state.playerstotal && !state.ok {
        let character = world.mens.get(slot(state.loop_index)?)?;
        if character.io && !character.dead && !character.dying {
            let me = world.mens.get(slot(state.mp_myid)?)?;
            if character.team != me.team {
                if character.hunt == state.mp_myid {
                    state.ok = true;
                }
                if dist2_d(
                    character.position_horizontal,
                    character.position_vertical,
                    me.position_horizontal,
                    me.position_vertical,
                ) < NEAR_ENEMY
                {
                    state.ok2 = true;
                }
            }
        }
        state.loop_index += 1.0;
    }
    Some(())
}
