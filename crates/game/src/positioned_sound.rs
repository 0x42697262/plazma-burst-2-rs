//! Where `play_sound` throws: the volumes it gives a sound at a point
//! that is not a number.
//!
//! With sound on (`nonmute`) and the game shown, `play_sound` sets the
//! two ear volumes `smod` and `smod2` from the point, writes them into
//! the channel's `SoundTransform` and plays the sound with it
//! (game/scripts/frame2.js:3654–3684). The audio player gives the
//! transform's volume and ear volumes to Web Audio gains
//! (game/scripts/libs/audio.js:225–231, 41–46), and the `value` setter of
//! an `AudioParam` throws a `TypeError` ("The provided float value is
//! non-finite") for NaN or an infinity. A point at a finite distance
//! gives finite volumes; a NaN coordinate gives NaN volumes, and the
//! sound throws before `last_channel` moves on (3718). Case 30 of the
//! nans test map moves a character to a region whose middle is NaN: the
//! teleport effect at its new place throws, and the trigger runner's
//! `catch` logs it (target/custom-trigger26).
//!
//! # Not modeled
//! The throw leaves its NaN volumes in the channel's transform and the
//! audio player's update callback on it, as the sound never starts and
//! is never disposed (audio.js:225–229). The next sound on that channel
//! sets the transform's `volume` first (3667), which runs the callback
//! with the old NaN ear volumes and throws again, so `last_channel`
//! never moves on and every later sound throws: two teleports into such
//! a region in one tick throw at both (target/custom-trigger27, the
//! second at its first effect). The translation does not keep the
//! channels' transforms.
use crate::contact::State;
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

/// Whether `play_sound` of a sound at `horizontal`, `vertical` throws:
/// with sound on and the game shown, where the volume `vol.volume`, the
/// left ear's `smod2` or the right ear's `smod` is not finite, in the
/// order the audio player sets them. The rest of `play_sound`, the
/// channel and its stop, is the sound's own: [`crate::contact::Event::PlaySound`].
///
/// Original: block in `$оp0Нc`, game/scripts/frame2.js:3654–3684
#[must_use]
pub fn play_sound_throws(state: &State, horizontal: f64, vertical: f64) -> bool {
    if !state.sound_mix.nonmute {
        return false;
    }
    if !state.main_timeline.game_visible {
        return false;
    }
    !are_volumes_finite(state, horizontal, vertical)
}

/// Whether `play_sound` of `DefineSoundSource(name)`, a sound a trigger
/// names, at `horizontal`, `vertical` throws: as
/// [`play_sound_throws`], and where the library holds no sound `name`
/// ([`crate::sound_library::is_library_sound`]; `None` for a name that
/// is no text): `JSAudio.StartSoundPlayback` throws for a key it lacks,
/// and a key `Object.prototype` gives is no sound object and throws at
/// its `_play`.
///
/// Original: block in `$оp0Нc`, game/scripts/frame2.js:3654–3684
/// Original: `JSAudio.StartSoundPlayback`, game/scripts/libs/audio.js:195–213
#[must_use]
pub fn play_named_sound_throws(
    state: &State,
    name: Option<&str>,
    horizontal: f64,
    vertical: f64,
) -> bool {
    if !state.sound_mix.nonmute {
        return false;
    }
    if !state.main_timeline.game_visible {
        return false;
    }
    let is_listed = name.is_some_and(crate::sound_library::is_library_sound);
    !are_volumes_finite(state, horizontal, vertical) || !is_listed
}

/// Whether the volume `vol.volume` and the ear volumes `smod2` and `smod`
/// `play_sound` gives a sound at `horizontal`, `vertical` are finite.
///
/// Original: block in `$оp0Нc`, game/scripts/frame2.js:3662–3684
fn are_volumes_finite(state: &State, horizontal: f64, vertical: f64) -> bool {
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
    state.sound_mix.master_volume.is_finite() && left.is_finite() && right.is_finite()
}
