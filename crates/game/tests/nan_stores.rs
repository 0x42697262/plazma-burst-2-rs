//! Hand-built checks of the NaN bits V8 keeps where the trigger runner
//! stores into an array of doubles ([`ElementStoreSites`]) and of where
//! `play_sound` throws on a sound at a NaN place
//! ([`play_sound_throws`]); the nans test map replays both
//! (target/custom-trigger26, `replay_trigger_runner`).
#![cfg(feature = "physics")]

use pb2_game::contact::State;
use pb2_game::double_elements::ElementStoreSites;
use pb2_game::positioned_sound::play_sound_throws;

/// `Infinity+-Infinity` on x64: the default NaN.
const COMPUTED_NAN: u64 = 0xFFF8_0000_0000_0000;

/// A signaling NaN, `Number(undefined)` in the pinned V8.
const SIGNALING_NAN: u64 = 0xFFF6_FFFF_FFF6_FFFF;

/// The NaN V8's runtime writes into an array of doubles.
const CANONICAL_NAN: u64 = 0x7FF8_0000_0000_0000;

/// A site of actions.js.
const SITE: u32 = 1020;

/// Another site.
const OTHER_SITE: u32 = 1021;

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

/// With sound on and the game shown, a NaN place throws and a finite or
/// infinite one does not; with sound off or the game hidden nothing
/// throws.
#[test]
fn a_sound_at_a_nan_place_throws() {
    let mut state = State::default();
    state.sound_mix.nonmute = true;
    state.main_timeline.game_visible = true;
    state.game_scale = 1.0;
    state.dist_to_face = 600.0;
    assert!(play_sound_throws(&state, f64::NAN, 0.0));
    assert!(play_sound_throws(&state, 0.0, f64::NAN));
    assert!(!play_sound_throws(&state, 300.0, -80.0));
    assert!(!play_sound_throws(&state, f64::INFINITY, -80.0));
    state.sound_mix.nonmute = false;
    assert!(!play_sound_throws(&state, f64::NAN, 0.0));
    state.sound_mix.nonmute = true;
    state.main_timeline.game_visible = false;
    assert!(!play_sound_throws(&state, f64::NAN, 0.0));
}
