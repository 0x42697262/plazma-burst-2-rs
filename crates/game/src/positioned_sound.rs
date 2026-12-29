//! Where `play_sound` and `play_sound_full` throw: the volumes a sound
//! gets at a point that is not a number, a name the sound library lacks,
//! and the channel such a throw leaves behind.
//!
//! With sound on (`nonmute`) and the game shown, `play_sound` stops the
//! channel of the slot `last_channel`, sets the two ear volumes `smod`
//! and `smod2` from the point, writes the master volume and then the ear
//! volumes into the slot's `SoundTransform` `vol3d[last_channel]` and
//! plays the sound with it, and only then moves `last_channel` on. The
//! audio player adds an update callback to the transform and calls it: it
//! gives the master volume and the ear volumes to Web Audio gains, whose
//! `value` setter throws a `TypeError` ("The provided float value is
//! non-finite") for NaN or an infinity (45). A point at a finite distance
//! gives finite volumes; a NaN coordinate gives NaN ones, and the play
//! throws with its callback left in the transform: the sound never
//! started, so no `ended` disposes it.
//!
//! Every later change of that transform calls the callback with its NaN
//! ear volumes and throws again. The next `play_sound` or
//! `play_sound_full` takes the same slot, as `last_channel` did not move,
//! and throws when it writes the master volume, before it writes the ear
//! volumes: `last_channel` never moves again and every later sound with
//! sound on throws
//! ([`crate::gravitator_sound::SoundMix::stranded_callback`]). The
//! stranded test map strands it on its load tick, after which the blade's
//! swing, the steps, the hits and the pickup throw into the game loop's
//! `catch` (target/frame-whole-nan-sounds, 31 ticks); the `nan_moves` map
//! strands it in the trigger runner.
//!
//! A name the library does not hold throws earlier, in
//! `JSAudio.StartSoundPlayback`, before any callback is added: it leaves
//! no stranded callback. A character's line ([`say`]) plays on a transform
//! of its own, with no test of sound being on: at a NaN place it throws
//! too, and strands only that transform (the `nan_say` test map).
use crate::atom::World;
use crate::contact::{Event, Events, Sound, State, VoiceList};
use crate::explosion::dist3_dm;
use crate::gravitator_sound::SoundTransform;
use crate::script_value::ScriptValue;
use crate::site::Site;

/// The middle of the screen, horizontally.
const SCREEN_MIDDLE: f64 = 400.0;

/// The distance of each ear from the middle of the screen.
const EAR_OFFSET: f64 = 300.0;

/// The height of the ears on the screen.
const EAR_HEIGHT: f64 = 200.0;

/// `vol3d[last_channel].volume=vol.volume` of `play_sound`, which calls a
/// stranded callback.
const VOLUME_LINE: Site = Site::Volume;

/// `vol3d[last_channel].volume=vol.volume` of `play_sound_full`.
const FULL_VOLUME_LINE: Site = Site::FullVolume;

/// `throw new Error('Sound … was not listed …')`: a sound the library lacks.
const UNLISTED_LINE: Site = Site::Unlisted;

/// `sound_obj._play()`, which a key of `Object.prototype` does not have.
const NO_SOUND_LINE: Site = Site::NoSound;

/// `gainNode.gain.value=soundTransform.volume` of the update callback.
const GAIN_LINE: Site = Site::Gain;

/// `this.leftGain.gain.value=value`.
const LEFT_GAIN_LINE: Site = Site::LeftGain;

/// `this.rightGain.gain.value=value`.
const RIGHT_GAIN_LINE: Site = Site::RightGain;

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
    /// The library holds no such sound: no callback.
    Unlisted,
    /// The update callback threw on a volume that is not finite and stays
    /// in the transform.
    Volumes,
}

/// Whether a positioned sound was heard and, when it was, the transform
/// the original wrote before playing it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SoundPlacement {
    /// Sound is off or the game is hidden: the original does nothing.
    Silent,
    /// The original stops the ring slot and plays the sound with this mix.
    Played(SoundTransform),
}

impl SoundPlacement {
    /// The transform when the sound plays, or `None` when it is silent.
    #[must_use]
    pub fn played(self) -> Option<SoundTransform> {
        match self {
            Self::Silent => None,
            Self::Played(transform) => Some(transform),
        }
    }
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
/// # Incomplete
/// The source play, the door's channel bookkeeping and the ring advance
/// belong to the desktop audio adapter; this function stops after the
/// transform is computed.
pub fn place_sound(
    state: &mut State,
    events: &mut Events,
    horizontal: f64,
    vertical: f64,
    listing: Listing,
) -> Option<SoundPlacement> {
    if !state.sound_mix.nonmute || !state.main_timeline.game_visible {
        return Some(SoundPlacement::Silent);
    }
    let (right, left) = place_ears(state, horizontal, vertical);
    if state.sound_mix.stranded_callback {
        events.push(Event::SoundOnStrandedChannel(horizontal, vertical));
        return crate::thrown::throw(state, VOLUME_LINE);
    }
    match listing {
        Listing::Listed => {}
        Listing::Unlisted => {
            events.push(Event::SoundThrew(
                horizontal,
                vertical,
                SoundThrow::Unlisted,
            ));
            return crate::thrown::throw(state, UNLISTED_LINE);
        }
        Listing::NoSound => {
            events.push(Event::SoundThrew(
                horizontal,
                vertical,
                SoundThrow::Unlisted,
            ));
            return crate::thrown::throw(state, NO_SOUND_LINE);
        }
    }
    let Some(line) = gain_throw_line(state, horizontal, vertical) else {
        return Some(SoundPlacement::Played(mix_transform(state, right, left)));
    };
    if !state.sound_mix.sound_plays {
        return Some(SoundPlacement::Played(mix_transform(state, right, left)));
    }
    state.sound_mix.stranded_callback = true;
    events.push(Event::SoundThrew(horizontal, vertical, SoundThrow::Volumes));
    crate::thrown::throw(state, line)
}

/// `play_sound(src, x, y)` of a sound of the game's own code: `None`
/// where it throws ([`place_sound`]), else [`Event::PlaySound`], whose
/// channel is the sound's own.
pub(crate) fn play_sound(
    state: &mut State,
    events: &mut Events,
    sound: Sound,
    horizontal: f64,
    vertical: f64,
) -> Option<()> {
    let Some(transform) =
        place_sound(state, events, horizontal, vertical, Listing::Listed)?.played()
    else {
        return Some(());
    };
    events.play_sound(sound, horizontal, vertical, transform);
    Some(())
}

/// `play_sound_full(src)`: with sound on and the game shown or the main
/// timeline away from `gaming`, it stops the slot's channel and writes
/// the master volume into the slot's transform first, which throws on a
/// stranded callback ([`Event::FullSoundOnStrandedChannel`]); else
/// [`Event::PlaySoundFull`]. Its ear volumes are 1.
pub fn play_sound_full(state: &mut State, events: &mut Events, sound: Sound) -> Option<()> {
    if !full_sound_is_heard(state) {
        return Some(());
    }
    if state.sound_mix.stranded_callback {
        events.push(Event::FullSoundOnStrandedChannel);
        return crate::thrown::throw(state, FULL_VOLUME_LINE);
    }
    events.push(Event::PlaySoundFull(sound, state.sound_mix.master_volume));
    Some(())
}

/// Whether `play_sound_full` is heard at the current page state.
#[must_use]
pub fn full_sound_is_heard(state: &State) -> bool {
    state.sound_mix.nonmute && (!is_gaming(state) || state.main_timeline.game_visible)
}

/// The transform `play_sound` builds at a place, before the sound source's
/// own custom volume is applied.
#[must_use]
pub fn positioned_transform(state: &State, horizontal: f64, vertical: f64) -> SoundTransform {
    let (right, left) = ears(state, horizontal, vertical);
    mix_transform(state, right, left)
}

/// The transform `say` builds at a place, before the source's custom volume
/// is applied twice.
#[must_use]
pub fn voice_transform(state: &State, horizontal: f64, vertical: f64) -> SoundTransform {
    let (right, left) = ears(state, horizontal, vertical);
    SoundTransform {
        left_to_left: left,
        left_to_right: 0.0,
        right_to_right: right,
        right_to_left: 0.0,
        volume: state.sound_mix.fx_volume,
    }
}

/// Build the plain stereo transform from the two ear volumes.
fn mix_transform(state: &State, right: f64, left: f64) -> SoundTransform {
    SoundTransform {
        left_to_left: left,
        left_to_right: 0.0,
        right_to_right: right,
        right_to_left: 0.0,
        volume: state.sound_mix.master_volume,
    }
}

/// Whether the main timeline shows its `gaming` label,
/// `"gaming"`.
fn is_gaming(state: &State) -> bool {
    crate::main_timeline::FrameLabel::from_frame(state.main_timeline_frame)
        == Some(crate::main_timeline::FrameLabel::Gaming)
}

/// The globals `smod` and `smod2`, the right and the left ear's volume of
/// a sound at `horizontal`, `vertical`: the distance of the face from the
/// screen over the distance of the sound from each ear.
fn place_ears(state: &mut State, horizontal: f64, vertical: f64) -> (f64, f64) {
    let (right, left) = ears(state, horizontal, vertical);
    state.sound_mix.smod = Some(right);
    state.sound_mix.smod2 = Some(left);
    (right, left)
}

/// The right and the left ear's volume of a sound at `horizontal`,
/// `vertical`.
fn ears(state: &State, horizontal: f64, vertical: f64) -> (f64, f64) {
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
    (right, left)
}

/// Where the update callback throws for a sound at `horizontal`,
/// `vertical`: the first of the master volume `vol.volume`, the left
/// ear's `smod2` and the right ear's `smod` that is not finite, in the
/// order it sets them; `None` where all are finite.
fn gain_throw_line(state: &State, horizontal: f64, vertical: f64) -> Option<Site> {
    let (right, left) = ears(state, horizontal, vertical);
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

/// Milliseconds after a line within which `say` keeps a character quiet.
const QUIET_AFTER_LINE: f64 = 500.0;

/// Whether a line plays within [`QUIET_AFTER_LINE`] of the last one,
/// `say`'s third argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speech {
    /// `say(mc,src)`: a line within 500 ms of the last is dropped.
    Quiet,
    /// `say(mc,src,true)`: the line always plays.
    Always,
}

/// `say(mens[index], voice[line], always)`: unless the line plays always,
/// a line within 500 ms of the last is dropped; else the character's
/// `last_say_sound` becomes `time`, its voice channel stops, the ear
/// volumes `smod` and `smod2` take the character's place, and the line
/// plays on a `SoundTransform` of its own ([`Event::Say`],
/// [`Event::SayAlways`]: the channel and the volumes are sound only). With
/// no sound test, where the master volume or an ear volume is not finite
/// and the sound plays, the audio player's update callback throws (the
/// stranded callback stays in that transform only): `None` with the
/// exception recorded. `None` too where the character does not exist.
pub(crate) fn say(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    (index, list, line): (f64, VoiceList, f64),
    time: f64,
    speech: Speech,
) -> Option<()> {
    let speaker = world.mens.get_mut(crate::atom::slot(index)?)?;
    let previous_line = match speaker.last_say_sound {
        ScriptValue::Number(said) if said != 0.0 && !said.is_nan() => said,
        ScriptValue::Undefined
        | ScriptValue::Null
        | ScriptValue::Boolean(_)
        | ScriptValue::Number(_) => 0.0,
    };
    let is_heard = speech == Speech::Always || time > previous_line + QUIET_AFTER_LINE;
    if !is_heard {
        return Some(());
    }
    speaker.last_say_sound = ScriptValue::Number(time);
    let at = (speaker.position_horizontal, speaker.position_vertical);
    place_ears(state, at.0, at.1);
    let transform = voice_transform(state, at.0, at.1);
    let event = match speech {
        Speech::Quiet => Event::Say(index, list, line, at, time, transform),
        Speech::Always => Event::SayAlways(index, list, line, at, time, transform),
    };
    events.push(event);
    let Some(throw_line) = gain_throw_line(state, at.0, at.1) else {
        return Some(());
    };
    if !state.sound_mix.sound_plays {
        return Some(());
    }
    crate::thrown::throw(state, throw_line)
}
