//! Hand-built checks of the NaN bits V8 keeps where the trigger runner
//! stores into an array of doubles ([`ElementStoreSites`]) and of where
//! `play_sound` throws on a sound at a NaN place
//! ([`place_sound`]); the nans test map replays both
//! (target/custom-trigger26, `replay_trigger_runner`).
#![cfg(feature = "physics")]

use pb2_game::contact::State;
use pb2_game::contact::{Event, Events, Sound};
use pb2_game::double_elements::ElementStoreSites;
use pb2_game::positioned_sound::{Listing, place_sound, play_sound_full};
use pb2_game::site::Site;
use pb2_game::thrown::catch;

/// `Infinity+-Infinity` on x64: the default NaN.
const COMPUTED_NAN: u64 = 0xFFF8_0000_0000_0000;

/// A signaling NaN, `Number(undefined)` in the pinned V8.
const SIGNALING_NAN: u64 = 0xFFF6_FFFF_FFF6_FFFF;

/// The NaN V8's runtime writes into an array of doubles.
const CANONICAL_NAN: u64 = 0x7FF8_0000_0000_0000;

/// A site of the original.
const SITE: Site = Site::MoveCharacters7;

/// Another site.
const OTHER_SITE: Site = Site::MoveCharacters8;

/// A site's first store of a NaN writes the canonical NaN; its next ones
/// keep the bits; another site starts over; a number is written as it is.
#[test]
fn a_sites_first_store_writes_the_canonical_nan() {
    let mut sites = ElementStoreSites::default();
    let mut element = 0.0;
    sites.store(SITE, &mut element, f64::from_bits(COMPUTED_NAN));
    assert_eq!(element.to_bits(), CANONICAL_NAN);
    sites.store(SITE, &mut element, f64::from_bits(COMPUTED_NAN));
    assert_eq!(element.to_bits(), COMPUTED_NAN);
    sites.store(OTHER_SITE, &mut element, f64::from_bits(COMPUTED_NAN));
    assert_eq!(element.to_bits(), CANONICAL_NAN);
    sites.store(OTHER_SITE, &mut element, 2.5);
    assert_eq!(element.to_bits(), 2.5_f64.to_bits());
}

/// A number warms the site too, and a handler silences a signaling NaN.
#[test]
fn a_handler_silences_a_signaling_nan() {
    let mut sites = ElementStoreSites::default();
    let mut element = 0.0;
    sites.store(SITE, &mut element, 1.5);
    sites.store(SITE, &mut element, f64::from_bits(SIGNALING_NAN));
    assert_eq!(element.to_bits(), 0xFFFE_FFFF_FFF6_FFFF);
}

/// A state with sound on and the game shown at scale 1.
fn heard() -> State {
    let mut state = State::default();
    state.sound_mix.nonmute = true;
    state.main_timeline.game_visible = true;
    state.game_scale = 1.0;
    state.dist_to_face = 600.0;
    state
}

/// With sound on and the game shown, a NaN place throws and strands the
/// channel; a finite or infinite one does not; with sound off or the
/// game hidden nothing throws, nor does a sound whose data the audio
/// player has not decoded (its `play` gives no channel).
#[test]
fn a_sound_at_a_nan_place_throws() {
    let mut events = Events::default();
    for (horizontal, vertical) in [(300.0, -80.0), (f64::INFINITY, -80.0)] {
        let mut state = heard();
        assert!(
            place_sound(
                &mut state,
                &mut events,
                horizontal,
                vertical,
                (Listing::Listed, Some("chat"))
            )
            .is_some()
        );
        assert!(!state.sound_mix.stranded_callback);
    }
    for (horizontal, vertical) in [(f64::NAN, 0.0), (0.0, f64::NAN)] {
        let mut state = heard();
        assert!(
            place_sound(
                &mut state,
                &mut events,
                horizontal,
                vertical,
                (Listing::Listed, Some("chat"))
            )
            .is_none()
        );
        assert!(state.sound_mix.stranded_callback);
        assert!(catch(&mut state).is_some());
    }
    let mut state = heard();
    state.sound_mix.nonmute = false;
    assert!(
        place_sound(
            &mut state,
            &mut events,
            f64::NAN,
            0.0,
            (Listing::Listed, Some("chat"))
        )
        .is_some()
    );
    let mut state = heard();
    state.main_timeline.game_visible = false;
    assert!(
        place_sound(
            &mut state,
            &mut events,
            f64::NAN,
            0.0,
            (Listing::Listed, Some("chat"))
        )
        .is_some()
    );
    let mut state = heard();
    state.sound_library.pending.insert(String::from("chat"));
    assert!(
        place_sound(
            &mut state,
            &mut events,
            f64::NAN,
            0.0,
            (Listing::Listed, Some("chat"))
        )
        .is_some()
    );
    assert!(!state.sound_mix.stranded_callback);
}

/// After a sound strands the channel, a sound at a finite place and a
/// sound heard everywhere throw too; a name the library lacks throws at
/// a NaN place without stranding it.
#[test]
fn every_sound_after_a_stranded_channel_throws() {
    let mut events = Events::default();
    let mut state = heard();
    assert!(
        place_sound(
            &mut state,
            &mut events,
            f64::NAN,
            0.0,
            (Listing::Listed, Some("chat"))
        )
        .is_none()
    );
    assert!(
        place_sound(
            &mut state,
            &mut events,
            300.0,
            -80.0,
            (Listing::Listed, Some("chat"))
        )
        .is_none()
    );
    assert_eq!(
        events.0.last(),
        Some(&Event::SoundOnStrandedChannel(300.0, -80.0))
    );
    assert!(play_sound_full(&mut state, &mut events, Sound::Chat).is_none());
    assert_eq!(events.0.last(), Some(&Event::FullSoundOnStrandedChannel));
    let mut state = heard();
    assert!(
        place_sound(
            &mut state,
            &mut events,
            f64::NAN,
            0.0,
            (Listing::Unlisted, Some("no_such_sound"))
        )
        .is_none()
    );
    assert!(!state.sound_mix.stranded_callback);
    assert!(
        place_sound(
            &mut state,
            &mut events,
            300.0,
            -80.0,
            (Listing::Listed, Some("chat"))
        )
        .is_some()
    );
    assert!(play_sound_full(&mut state, &mut events, Sound::Chat).is_some());
}
