//! Where `play_sound` and `play_sound_full` throw: the volumes a sound
//! gets at a point that is not a number, a name the sound library lacks,
//! and the channel such a throw leaves behind.
//!
//! With sound on (`nonmute`) and the game shown, `play_sound` stops the
//! channel of the slot `last_channel`, sets the two ear volumes `smod`
//! and `smod2` from the point, writes the master volume and then the ear
//! volumes into the slot's `SoundTransform` `vol3d[last_channel]` and
//! plays the sound with it (game/scripts/frame2.js:3651–3684), and only
//! then moves `last_channel` on (3718–3720). The audio player adds an
//! update callback to the transform and calls it (libs/audio.js:225–234):
//! it gives the master volume and the ear volumes to Web Audio gains,
//! whose `value` setter throws a `TypeError` ("The provided float value
//! is non-finite") for NaN or an infinity (audio.js:41, 45). A point at a
//! finite distance gives finite volumes; a NaN coordinate gives NaN ones,
//! and the play throws with its callback left in the transform: the
//! sound never started, so no `ended` disposes it (audio.js:238–260).
//!
//! Every later change of that transform calls the callback with its NaN
//! ear volumes and throws again. The next `play_sound` or
//! `play_sound_full` takes the same slot, as `last_channel` did not move,
//! and throws when it writes the master volume (frame2.js:3667, 3735),
//! before it writes the ear volumes: `last_channel` never moves again and
//! every later sound with sound on throws
//! ([`crate::gravitator_sound::SoundMix::stranded_callback`]). The
//! stranded test map strands it on its load tick, after which the blade's
//! swing, the steps, the hits and the pickup throw into the game loop's
//! `catch` (target/frame-whole-nan-sounds, 31 ticks); the `nan_moves` map
//! strands it in the trigger runner.
//!
//! A name the library does not hold throws earlier, in
//! `JSAudio.StartSoundPlayback` (audio.js:195–213), before any callback is
//! added: it leaves no stranded callback.
use crate::contact::{Event, Events, Sound, State};
use crate::explosion::dist3_dm;

/// The middle of the screen, horizontally.
///
/// Original: literal in `$оp0Нc`, game/scripts/frame2.js:3662–3663
const SCREEN_MIDDLE: f64 = 400.0;

/// The distance of each ear from the middle of the screen.
///
/// Original: literal in `$оp0Нc`, game/scripts/frame2.js:3662–3663
const EAR_OFFSET: f64 = 300.0;

/// The height of the ears on the screen.
///
/// Original: literal in `$оp0Нc`, game/scripts/frame2.js:3662–3663
const EAR_HEIGHT: f64 = 200.0;

/// The script of `play_sound` and `play_sound_full`.
const SOUND_SCRIPT: &str = "frame2.js";

/// The script of the audio player.
const AUDIO_SCRIPT: &str = "libs/audio.js";

/// `vol3d[last_channel].volume=vol.volume` of `play_sound`, which calls a
/// stranded callback.
///
/// Original: line of `$оp0Нc`, game/scripts/frame2.js:3667–3667
const VOLUME_LINE: u32 = 3667;

/// `vol3d[last_channel].volume=vol.volume` of `play_sound_full`.
///
/// Original: line of `$Аоео0`, game/scripts/frame2.js:3735–3735
const FULL_VOLUME_LINE: u32 = 3735;

/// `throw new Error('Sound … was not listed in sounds.js')`.
///
/// Original: line of `JSAudio.StartSoundPlayback`, game/scripts/libs/audio.js:202–202
const UNLISTED_LINE: u32 = 202;

/// `sound_obj._play()`, which a key of `Object.prototype` does not have.
///
/// Original: line of `JSAudio.StartSoundPlaybackByObj`, game/scripts/libs/audio.js:217–217
const NO_SOUND_LINE: u32 = 217;

/// `gainNode.gain.value=soundTransform.volume` of the update callback.
///
/// Original: line of the update callback, game/scripts/libs/audio.js:227–227
const GAIN_LINE: u32 = 227;

/// `this.leftGain.gain.value=value`.
///
/// Original: `leftVolume` setter, game/scripts/libs/audio.js:41–41
const LEFT_GAIN_LINE: u32 = 41;

/// `this.rightGain.gain.value=value`.
///
/// Original: `rightVolume` setter, game/scripts/libs/audio.js:45–45
const RIGHT_GAIN_LINE: u32 = 45;

/// Whether the sound library holds the sound a `play_sound` plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listing {
    /// A sound of the game's own code, which the library holds.
    Listed,
    /// A name the library does not hold (`undefined` in
    /// `library_sounds`).
    Unlisted,
    /// A member of `Object.prototype`, such as `toString`: no sound
    /// object.
    NoSound,
}

/// Why a `play_sound` threw after it wrote its ear volumes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundThrow {
    /// The library holds no such sound (audio.js:202, 217): no callback.
    Unlisted,
    /// The update callback threw on a volume that is not finite and stays
    /// in the transform (audio.js:225–234).
    Volumes,
}

/// The listing of the sound a trigger names, `DefineSoundSource(name)`:
/// `None` for a name that is no text.
#[must_use]
pub fn listing_of(name: Option<&str>) -> Listing {
    match name {
        Some(text) if crate::sound_library::is_library_sound(text) => Listing::Listed,
        Some(text) if crate::sound_library::is_prototype_member(text) => Listing::NoSound,
        _ => Listing::Unlisted,
    }
}

/// `play_sound(src, x, y)` up to the play: `None` where it throws, with
/// the event that says how ([`Event::SoundOnStrandedChannel`],
/// [`Event::SoundThrew`]) and the exception recorded; else the caller
/// sends the sound's own event. With sound off or the game hidden it does
/// nothing.
///
/// Original: block in `$оp0Нc`, game/scripts/frame2.js:3651–3684
pub fn place_sound(
    state: &mut State,
    events: &mut Events,
    horizontal: f64,
    vertical: f64,
    listing: Listing,
) -> Option<()> {
    if !state.sound_mix.nonmute || !state.main_timeline.game_visible {
        return Some(());
    }
    if state.sound_mix.stranded_callback {
        events.push(Event::SoundOnStrandedChannel(horizontal, vertical));
        return crate::thrown::throw(state, SOUND_SCRIPT, VOLUME_LINE);
    }
    match listing {
        Listing::Listed => {}
        Listing::Unlisted => {
            events.push(Event::SoundThrew(
                horizontal,
                vertical,
                SoundThrow::Unlisted,
            ));
            return crate::thrown::throw(state, AUDIO_SCRIPT, UNLISTED_LINE);
        }
        Listing::NoSound => {
            events.push(Event::SoundThrew(
                horizontal,
                vertical,
                SoundThrow::Unlisted,
            ));
            return crate::thrown::throw(state, AUDIO_SCRIPT, NO_SOUND_LINE);
        }
    }
    let Some(line) = gain_throw_line(state, horizontal, vertical) else {
        return Some(());
    };
    if !state.sound_mix.sound_plays {
        return Some(());
    }
    state.sound_mix.stranded_callback = true;
    events.push(Event::SoundThrew(horizontal, vertical, SoundThrow::Volumes));
    crate::thrown::throw(state, AUDIO_SCRIPT, line)
}

/// `play_sound(src, x, y)` of a sound of the game's own code: `None`
/// where it throws ([`place_sound`]), else [`Event::PlaySound`], whose
/// channel is the sound's own.
///
/// Original: block in `$оp0Нc`, game/scripts/frame2.js:3654–3684
pub(crate) fn play_sound(
    state: &mut State,
    events: &mut Events,
    sound: Sound,
    horizontal: f64,
    vertical: f64,
) -> Option<()> {
    place_sound(state, events, horizontal, vertical, Listing::Listed)?;
    events.play_sound(sound, horizontal, vertical);
    Some(())
}

/// `play_sound_full(src)`: with sound on and the game shown or the main
/// timeline away from `gaming`, it stops the slot's channel and writes
/// the master volume into the slot's transform first, which throws on a
/// stranded callback ([`Event::FullSoundOnStrandedChannel`]); else
/// [`Event::PlaySoundFull`]. Its ear volumes are 1.
///
/// Original: block in `$Аоео0`, game/scripts/frame2.js:3725–3735
pub fn play_sound_full(state: &mut State, events: &mut Events, sound: Sound) -> Option<()> {
    let is_heard =
        state.sound_mix.nonmute && (!is_gaming(state) || state.main_timeline.game_visible);
    if is_heard && state.sound_mix.stranded_callback {
        events.push(Event::FullSoundOnStrandedChannel);
        return crate::thrown::throw(state, SOUND_SCRIPT, FULL_VOLUME_LINE);
    }
    events.push(Event::PlaySoundFull(sound));
    Some(())
}

/// Whether the main timeline shows its `gaming` label, `$АОеe`.
fn is_gaming(state: &State) -> bool {
    crate::main_timeline::FrameLabel::from_frame(state.main_timeline_frame)
        == Some(crate::main_timeline::FrameLabel::Gaming)
}

/// Where the update callback throws for a sound at `horizontal`,
/// `vertical`: the first of the master volume `vol.volume`, the left
/// ear's `smod2` and the right ear's `smod` that is not finite, in the
/// order it sets them; `None` where all are finite.
///
/// Original: block in `$оp0Нc`, game/scripts/frame2.js:3662–3684
fn gain_throw_line(state: &State, horizontal: f64, vertical: f64) -> Option<u32> {
    let right = state.dist_to_face
        / dist3_dm(
            horizontal * state.game_scale + state.game_horizontal - SCREEN_MIDDLE - EAR_OFFSET,
            vertical * state.game_scale + state.game_vertical - EAR_HEIGHT,
            state.dist_to_face,
        );
    let left = state.dist_to_face
        / dist3_dm(
            horizontal * state.game_scale + state.game_horizontal - SCREEN_MIDDLE + EAR_OFFSET,
            vertical * state.game_scale + state.game_vertical - EAR_HEIGHT,
            state.dist_to_face,
        );
    if !state.sound_mix.master_volume.is_finite() {
        return Some(GAIN_LINE);
    }
    if !left.is_finite() {
        return Some(LEFT_GAIN_LINE);
    }
    if !right.is_finite() {
        return Some(RIGHT_GAIN_LINE);
    }
    None
}
