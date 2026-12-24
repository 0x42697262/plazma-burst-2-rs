//! `update_gravitator_vol` (frame2.js:43213–43522): the looping sounds of a
//! level. The gravitator decorations near the screen set the gravitator
//! hum's stereo volume through the globals `xx`, `yy`, `xx2` and `yy2`;
//! enemies hunting or near the local player raise the music, which the
//! wind and the base ambience make room for. The sound channels are
//! events; the globals the function leaves (`xx`, `yy`, `xx2`, `yy2`,
//! `smod`, `smod2`, `ok`, `ok2`, `i`, `i3` and the music's) are state.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State};
use crate::explosion::dist3_dm;
use crate::map_load::level::Level;
use crate::physics::dist2_d;
use crate::script_value::UNDEFINED_NUMBER;

/// Frame of the main timeline labeled `gaming`, `startup` and
/// `name_prompt` (game/scripts/flash.js:3384, 3386, 3401).
///
/// Original: literals in `frame_to_label`, game/scripts/flash.js:3384–3401
const FRAMES: (f64, f64, f64) = (18.0, 1.0, 3.0);

/// Offsets of the two ears from the screen's corner: the middle 400, the
/// ears 300 to either side, the height 200.
///
/// Original: literals in `$рTоОc`, game/scripts/frame2.js:43237–43238
const EARS: (f64, f64, f64) = (400.0, 300.0, 200.0);

/// Share of each decoration's loudness in an ear, and what it adds to the
/// crossed channels.
///
/// Original: literals in `$рTоОc`, game/scripts/frame2.js:43240–43244
const DECOR_SHARE: (f64, f64) = (0.5, 0.0);

/// Loudness below which every channel is silenced.
///
/// Original: literal in `$рTоОc`, game/scripts/frame2.js:43248–43251
const QUIET: f64 = 0.1;

/// Loudest volume of a channel.
///
/// Original: literal in `$рTоОc`, game/scripts/frame2.js:43264–43267
const LOUDEST: f64 = 1.0;

/// `hunt` of a character hunting no one.
///
/// Original: literal in `$рTоОc`, game/scripts/frame2.js:43298–43298
const NO_HUNT: f64 = -1.0;

/// Distance within which an enemy makes the music play.
///
/// Original: literal in `$рTоОc`, game/scripts/frame2.js:43311–43311
const NEAR_ENEMY: f64 = 400.0;

/// Ticks of calm after which the music fades, and its fade per tick.
///
/// Original: literals in `$рTоОc`, game/scripts/frame2.js:43323–43327
const CALM: (f64, f64) = (100.0, 0.01);

/// The music's rise while hunted, the share of the full volume it rises
/// to otherwise, and that rise.
///
/// Original: literals in `$рTоОc`, game/scripts/frame2.js:43333–43336
const MUSIC_RISE: (f64, f64, f64) = (0.04, 0.4, 0.02);

/// Height above the local player's position at which the wind tests the
/// backgrounds, and the wind's step.
///
/// Original: literals in `$рTоОc`, game/scripts/frame2.js:43355–43363
const WIND: (f64, f64) = (41.0, 0.1);

/// The wind's bounds.
///
/// Original: literals in `$рTоОc`, game/scripts/frame2.js:43365–43368
const WIND_BOUNDS: (f64, f64) = (1.0, 0.0);

/// `fx_volume` and `music_volume` where they are declared.
///
/// Original: literals, game/scripts/frame2.js:2417–2418
const VOLUMES: (f64, f64) = (0.5, 0.5);

/// `CUSTOM_MUSIC_VOLUME` where it is declared.
///
/// Original: literal, game/scripts/frame2.js:2419–2419
const CUSTOM_MUSIC_VOLUME: f64 = 0.5;

/// A channel's `volume` at the function's end.
///
/// Original: literals in `$рTоОc`, game/scripts/frame2.js:43516–43520
const FULL_VOLUME: f64 = 1.0;

/// The looping sounds of a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopSound {
    /// The gravitator hum `$IМleTM` on `gravitatorch`.
    Gravitator,
    /// The music `$ооМHHc` on `musch`.
    Music,
    /// The wind `$pОpIO` on `$lТ0Ol`.
    AmbientWind,
    /// The base ambience `$lНc0l` on `$АсМАl`.
    AmbientBase,
    /// The menu song `$lelНlM` on `main_song_ch`.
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
    /// (game/scripts/flash.js `SoundTransform`).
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
}

/// The sound globals `update_gravitator_vol` keeps.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Each flag is a global of the original"
)]
pub struct SoundMix {
    /// Sound is on, `nonmute` (`$0cо0l`): `true` unless a channel could
    /// not be made (frame2.js:3600–3610).
    pub nonmute: bool,
    /// A sound's `play` returns a channel: the page's sound system, an
    /// input.
    pub sound_plays: bool,
    /// The transform of the slot `last_channel`, `vol3d[last_channel]`,
    /// holds the update callback of a sound whose volume was not finite,
    /// with that volume (libs/audio.js:225–234): every later change of
    /// the transform throws, so every later `play_sound` and
    /// `play_sound_full` throws on it (frame2.js:3667, 3735) and
    /// `last_channel` never moves on ([`crate::positioned_sound`]). Not an
    /// original global: the state of the object `vol3d[last_channel]`.
    pub stranded_callback: bool,
    /// `grav_working` (`$l0ТрОр`), `true` where it is declared (43104).
    pub grav_working: bool,
    /// `mus_working` (`$1leppр`), `true` (43105).
    pub mus_working: bool,
    /// `am_base_working` (`$eeАеcМ`), `true` (43106).
    pub am_base_working: bool,
    /// `am_wind_working` (`$M1МlсН`), `true` (43107).
    pub am_wind_working: bool,
    /// `main_song_working` (`$epооH0`), `true` (43108).
    pub main_song_working: bool,
    /// `gravitatorch` (`$AAOОo`) holds a channel: a new channel where it
    /// is declared (4097), `null` where `play` returns none (43282).
    pub has_gravitator_channel: bool,
    /// `musch` (`$р01AA`) holds a channel: a new channel (4102).
    pub has_music_channel: bool,
    /// `gravitator_transform` (`$OНOНpe`), `new SoundTransform(0)` (43099).
    pub gravitator_transform: SoundTransform,
    /// `mus_transform` (`$OТосоO`) (43100).
    pub mus_transform: SoundTransform,
    /// `am_base_transform` (`$е0lНА`) (43101).
    pub am_base_transform: SoundTransform,
    /// `am_wind_transform` (`$TоМрO`) (43102).
    pub am_wind_transform: SoundTransform,
    /// `main_song_transform` (`$cеАoМH`) (43103).
    pub main_song_transform: SoundTransform,
    /// `smod` (`$еT0oT`): the left ear's loudness of the last decoration;
    /// `undefined` (`None`) until the first, as it is never declared.
    pub smod: Option<f64>,
    /// `smod2` (`$рОIОр`): the right ear's, `undefined` until the first.
    pub smod2: Option<f64>,
    /// `vol.volume` (`$ТрОТе`, `new SoundTransform(fx_volume)` at 3615).
    pub master_volume: f64,
    /// The setting `fx_volume` (`$АHсее`), 0.5 (2417).
    pub fx_volume: f64,
    /// The setting `music_volume` (`$cI0ее`), 0.5 (2418).
    pub music_volume: f64,
    /// `$popТо`: the map has no wind, `false` (2358), set by the map
    /// (11993).
    pub no_wind: bool,
    /// `wind_base` (`$peccс`), 0 (4100).
    pub wind_base: f64,
    /// `$0HНTI`: when the menu song last started, never declared.
    pub main_song_started: Option<f64>,
    /// `vol2.volume` (`$ОАМoo`, `new SoundTransform(music_volume)` at
    /// 3616), the music's transform; sound only.
    pub vol2_volume: f64,
    /// `vol2_custom.volume` (`$eАolА`, `new
    /// SoundTransform(CUSTOM_MUSIC_VOLUME)` at 3617); sound only.
    pub vol2_custom_volume: f64,
    /// The setting `CUSTOM_MUSIC_VOLUME`, 0.5 (2419).
    pub custom_music_volume: f64,
}

impl Default for SoundMix {
    fn default() -> Self {
        let (fx_volume, music_volume) = VOLUMES;
        Self {
            nonmute: true,
            sound_plays: true,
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

/// `$ееlTO`: `value` held within 0 and 1.
///
/// Original: `$ееlTO`, game/scripts/frame2.js:5424–5431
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

/// `$АHAАp`: the main timeline is past the start and the name prompt, so
/// the menu song may play.
///
/// Original: `$АHAАp`, game/scripts/frame2.js:3871–3874
#[expect(clippy::float_cmp, reason = "The original compares with `!==`")]
fn menu_song_allowed(state: &State) -> bool {
    let (_, startup, name_prompt) = FRAMES;
    state.main_timeline_frame != name_prompt && state.main_timeline_frame != startup
}

/// `trace_bg`: a background holds the point; the loop variable is the
/// global `i3`.
///
/// Original: `$Оoеe1`, game/scripts/frame2.js:9146–9157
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
///
/// Original: `$рTоОc`, game/scripts/frame2.js:43213–43522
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
///
/// Original: block in `$рTоОc`, game/scripts/frame2.js:43219–43275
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
///
/// Original: `$cAIоo`, `$cAHOр`, `$pТОM0`, `$А1Оер`, `$cАесН`, `$1Н1AT` and `$АоMpА` in `$оTрсрp`, game/scripts/spritesheets.js:810–816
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
/// `afterFrameChange`, spritesheets.js:858–864): on a gravitator frame it
/// joins the set [`Level::gravitator_decors`] unless it is in it, on any
/// other frame it leaves it. The clip's flag `$НHеI1c`, which the
/// original tests, is whether it is in the set: only the set's `clear` at
/// a level start (frame18.js:63) leaves a flag set, on a clip of the level
/// before.
///
/// Original: `$оTрсрp`, game/scripts/spritesheets.js:808–832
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

/// A stopped gravitator hum plays again.
///
/// Original: block in `$рTоОc`, game/scripts/frame2.js:43278–43288
fn restart_gravitator(state: &mut State, events: &mut Events) {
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
    mix.has_gravitator_channel = mix.sound_plays;
    if mix.has_gravitator_channel {
        mix.grav_working = true;
    }
}

/// In a level: the music rises with danger, the wind follows the open
/// sky, and the menu song is silent.
///
/// Original: block in `$рTоОc`, game/scripts/frame2.js:43294–43395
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
///
/// Original: block in `$рTоОc`, game/scripts/frame2.js:43317–43345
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
///
/// Original: block in `$рTоОc`, game/scripts/frame2.js:43369–43394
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
///
/// Original: block in `$рTоОc`, game/scripts/frame2.js:43396–43429
fn mix_menu(state: &mut State, events: &mut Events, clock: &mut impl FnMut() -> f64) {
    let allowed = menu_song_allowed(state);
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
        if mix.sound_plays {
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
///
/// Original: block in `$рTоОc`, game/scripts/frame2.js:43430–43435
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
///
/// Original: block in `$рTоОc`, game/scripts/frame2.js:43437–43493
fn restart_loops(state: &mut State, events: &mut Events) {
    let allowed = menu_song_allowed(state);
    let mix = &mut state.sound_mix;
    if !mix.mus_working {
        if mix.has_music_channel {
            events.push(Event::LoopSound(LoopSound::Music, LoopSoundAction::Stop));
        }
        events.push(Event::LoopSound(
            LoopSound::Music,
            LoopSoundAction::Play(mix.mus_transform),
        ));
        if mix.sound_plays {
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
        if mix.sound_plays {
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
        if mix.sound_plays {
            mix.am_base_working = true;
        }
    }
    if !mix.main_song_working && allowed {
        events.push(Event::LoopSound(LoopSound::MainSong, LoopSoundAction::Stop));
        events.push(Event::LoopSound(
            LoopSound::MainSong,
            LoopSoundAction::Play(mix.main_song_transform),
        ));
        if mix.sound_plays {
            mix.main_song_working = true;
        }
    }
}

/// Whose the music is: `ok2` when the local player hunts or an enemy is
/// near, `ok` when an enemy hunts the local player.
///
/// Original: block in `$рTоОc`, game/scripts/frame2.js:43294–43315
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
