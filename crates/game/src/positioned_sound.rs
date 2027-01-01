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
use crate::script_value::ScriptValue;
use crate::site::Site;
use crate::sound_library::DEFAULT_CUSTOM_VOLUME;

/// The smallest magnitude of an `f64` that rounds to infinity as an IEEE
/// 754 single-precision float (`2^128 - 2^103`, half an ulp above
/// `f32::MAX`): Web Audio's gain setters reject values of this magnitude
/// or larger, and NaN, with a `TypeError`.
const FLOAT32_OVERFLOW: f64 = f64::from_bits(0x47ef_ffff_f000_0000);

/// The volume multiplier `say` applies to its new transform before
/// `play`.
const SAY_VOLUME_FACTOR: f64 = 1.5;

/// Whether `value` converts to a finite IEEE 754 single-precision float
/// for a Web Audio `AudioParam` gain setter.
fn is_finite_float32(value: f64) -> bool {
    value.is_finite() && value.abs() < FLOAT32_OVERFLOW
}

/// The volume `DefineSoundSource.play` passes to the audio player:
/// `master * custom_volume` on a cloned transform when `custom_volume`
/// differs from 1, else `master` on the caller's transform itself.
fn scaled_volume(master: f64, custom_volume: f64) -> (f64, bool) {
    let is_cloned = custom_volume != DEFAULT_CUSTOM_VOLUME;
    let volume = if is_cloned {
        master * custom_volume
    } else {
        master
    };
    (volume, is_cloned)
}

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
/// nothing. `sound` is the library's id of the sound, which decides
/// whether its `play` gives a channel
/// ([`crate::sound_library::SoundLibrary::plays`]): only then does a
/// volume that is not finite throw in the audio player's update callback.
/// `sound` is `None` only for a trigger's name that is no text, whose
/// listing is [`Listing::Unlisted`] and throws first.
pub fn place_sound(
    state: &mut State,
    events: &mut Events,
    horizontal: f64,
    vertical: f64,
    source: (Listing, Option<&str>),
) -> Option<()> {
    place_sound_with_volume(
        state,
        events,
        horizontal,
        vertical,
        source,
        DEFAULT_CUSTOM_VOLUME,
    )
}

/// [`place_sound`] for a sound source whose `custom_volume` may differ
/// from 1: when `custom_volume` is not 1, `DefineSoundSource.play`
/// clones the slot's `SoundTransform` and scales its volume by
/// `custom_volume`, so a gain throw can trigger on an overflowed
/// single-precision float and leaves the callback on the discarded clone
/// rather than stranding the slot's transform.
pub fn place_sound_with_volume(
    state: &mut State,
    events: &mut Events,
    horizontal: f64,
    vertical: f64,
    (listing, sound): (Listing, Option<&str>),
    custom_volume: f64,
) -> Option<()> {
    if !state.sound_mix.nonmute || !state.main_timeline.game_visible {
        return Some(());
    }
    place_ears(state, horizontal, vertical);
    if state.sound_mix.stranded_callback {
        events.push(Event::SoundOnStrandedChannel(horizontal, vertical));
        return crate::thrown::throw(state, VOLUME_LINE);
    }
    match listing {
        Listing::Listed => {}
        Listing::Unlisted => {
            if !state.sound_library.structure_loaded {
                return Some(());
            }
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
    let (volume, is_cloned) = scaled_volume(state.sound_mix.master_volume, custom_volume);
    let Some(line) = gain_throw_line(state, horizontal, vertical, volume) else {
        return Some(());
    };
    if !state.sound_library.plays(sound?) {
        return Some(());
    }
    if !is_cloned {
        state.sound_mix.stranded_callback = true;
    }
    events.push(Event::SoundThrew(horizontal, vertical, SoundThrow::Volumes));
    crate::thrown::throw(state, line)
}

/// `play_sound(src, x, y)` of a sound of the game's own code: `None`
/// where it throws ([`place_sound_with_volume`]), else
/// [`Event::PlaySound`], whose channel is the sound's own.
pub(crate) fn play_sound(
    state: &mut State,
    events: &mut Events,
    sound: Sound,
    horizontal: f64,
    vertical: f64,
) -> Option<()> {
    place_sound_with_volume(
        state,
        events,
        horizontal,
        vertical,
        (Listing::Listed, Some(sound.library_name())),
        sound.custom_volume(),
    )?;
    events.play_sound(sound, horizontal, vertical);
    Some(())
}

/// The checks `play_sound_full` makes before moving `last_channel` on:
/// with sound on and the game shown or the main timeline away from
/// `gaming`, a stranded slot throws on its volume write, an unlisted
/// sound throws once the list is read, and a decoded sound whose scaled
/// gain is not a finite single-precision float throws in the update
/// callback (stranding the slot only when `custom_volume` is 1).
fn check_full_sound(
    state: &mut State,
    events: &mut Events,
    (listing, sound): (Listing, Option<&str>),
    custom_volume: f64,
) -> Option<()> {
    let is_heard =
        state.sound_mix.nonmute && (!is_gaming(state) || state.main_timeline.game_visible);
    if !is_heard {
        return Some(());
    }
    if state.sound_mix.stranded_callback {
        events.push(Event::FullSoundOnStrandedChannel);
        return crate::thrown::throw(state, FULL_VOLUME_LINE);
    }
    match listing {
        Listing::Listed => {}
        Listing::Unlisted => {
            if !state.sound_library.structure_loaded {
                return Some(());
            }
            events.push(Event::FullSoundThrew(SoundThrow::Unlisted));
            return crate::thrown::throw(state, UNLISTED_LINE);
        }
        Listing::NoSound => {
            events.push(Event::FullSoundThrew(SoundThrow::Unlisted));
            return crate::thrown::throw(state, NO_SOUND_LINE);
        }
    }
    let (volume, is_cloned) = scaled_volume(state.sound_mix.master_volume, custom_volume);
    if is_finite_float32(volume) {
        return Some(());
    }
    if !state.sound_library.plays(sound?) {
        return Some(());
    }
    if !is_cloned {
        state.sound_mix.stranded_callback = true;
    }
    events.push(Event::FullSoundThrew(SoundThrow::Volumes));
    crate::thrown::throw(state, GAIN_LINE)
}

/// `play_sound_full(src)`: with sound on and the game shown or the main
/// timeline away from `gaming`, it stops the slot's channel and writes
/// the master volume into the slot's transform first, which throws on a
/// stranded callback ([`Event::FullSoundOnStrandedChannel`]) or on a
/// scaled gain that is not a finite single-precision float
/// ([`Event::FullSoundThrew`]); else [`Event::PlaySoundFull`]. Its ear
/// volumes are 1.
pub fn play_sound_full(state: &mut State, events: &mut Events, sound: Sound) -> Option<()> {
    check_full_sound(
        state,
        events,
        (Listing::Listed, Some(sound.library_name())),
        sound.custom_volume(),
    )?;
    events.push(Event::PlaySoundFull(sound));
    Some(())
}

/// `play_sound_full(DefineSoundSource(name))` with its `custom_volume`
/// set: as [`play_sound_full`], the sound the library names
/// ([`Event::PlaySoundSourceFull`], `None` for no name), its transform a
/// copy at that volume when `custom_volume` differs from 1.
pub fn play_sound_source_full(
    state: &mut State,
    events: &mut Events,
    name: Option<alloc::string::String>,
    custom_volume: f64,
) -> Option<()> {
    check_full_sound(
        state,
        events,
        (listing_of(name.as_deref()), name.as_deref()),
        custom_volume,
    )?;
    events.push(Event::PlaySoundSourceFull(name, custom_volume));
    Some(())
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
fn place_ears(state: &mut State, horizontal: f64, vertical: f64) {
    let (right, left) = ears(state, horizontal, vertical);
    state.sound_mix.smod = Some(right);
    state.sound_mix.smod2 = Some(left);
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
/// `vertical` with transform volume `volume`: the first of `volume`,
/// the left ear's `smod2` and the right ear's `smod` that is not a
/// finite single-precision float, in the order it sets them; `None`
/// where all are finite.
fn gain_throw_line(state: &State, horizontal: f64, vertical: f64, volume: f64) -> Option<Site> {
    let (right, left) = ears(state, horizontal, vertical);
    if !is_finite_float32(volume) {
        return Some(GAIN_LINE);
    }
    if !is_finite_float32(left) {
        return Some(LEFT_GAIN_LINE);
    }
    if !is_finite_float32(right) {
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
    let event = match speech {
        Speech::Quiet => Event::Say(index, list, line, at, time),
        Speech::Always => Event::SayAlways(index, list, line, at, time),
    };
    events.push(event);
    place_ears(state, at.0, at.1);
    let voice_held = world.mens.get(crate::atom::slot(index)?)?.voice_held;
    let voice_sound = match voice_held {
        crate::map_load::voices::VoiceHeld::Table(Some(name)) => {
            crate::map_load::voices::voice_line_sound(name, list, line)
        }
        crate::map_load::voices::VoiceHeld::Table(None)
        | crate::map_load::voices::VoiceHeld::Undefined
        | crate::map_load::voices::VoiceHeld::Inherited(_) => None,
    };
    let custom_volume = voice_sound.map_or(
        DEFAULT_CUSTOM_VOLUME,
        crate::sound_library::library_custom_volume,
    );
    let base_volume = state.sound_mix.master_volume * custom_volume * SAY_VOLUME_FACTOR;
    let (volume, _) = scaled_volume(base_volume, custom_volume);
    let Some(throw_line) = gain_throw_line(state, at.0, at.1, volume) else {
        return Some(());
    };
    let sound = voice_sound?;
    if !state.sound_library.plays(sound) {
        return Some(());
    }
    crate::thrown::throw(state, throw_line)
}
