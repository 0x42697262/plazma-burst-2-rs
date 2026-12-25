//! The badge timer every map load sets (frame2.js:10597–10607,
//! `pb2_game::badge::award_level_badge`) on states built by hand: badge 24
//! in a forced custom map, and its sound throwing on a stranded channel.
//! The whole-frame captures show both between two samples: the stranded
//! map (target/frame-whole-nan-sounds) has badge 24 counted and reached
//! between ticks 38 and 39 with `LAST_BADGE` still 0, the `nan_bullets` map
//! (target/frame-whole-nan-bullets) between ticks 21 and 40 with
//! `LAST_BADGE` at the clock.
#![cfg(feature = "physics")]

use pb2_game::badge::award_level_badge;
use pb2_game::contact::{Event, Events, State};
use pb2_game::thrown::Exception;

/// A single-player level of a forced custom map with badges on, sound on
/// and the game shown.
fn custom_map() -> State {
    let mut state = State {
        force_custom_map: true,
        ..State::default()
    };
    state.main_timeline.level_start.badges_enabled = true;
    state.sound_mix.nonmute = true;
    state.main_timeline.game_visible = true;
    state
}

/// The custom map's badge is counted, reached at the clock's time, said
/// in the chat and saved.
#[test]
fn a_custom_map_counts_its_badge() {
    let mut state = custom_map();
    let mut events = Events::default();
    assert_eq!(
        award_level_badge(&mut state, &mut events, &|| 1234.0),
        Some(())
    );
    assert_eq!(
        state.badges.badge_stat.get(24).map(|count| count.to_bits()),
        Some(1.0_f64.to_bits())
    );
    assert_eq!(state.badges.badge_reached.get(24), Some(&true));
    assert_eq!(state.respawn.last_badge.to_bits(), 1234.0_f64.to_bits());
    assert!(events.0.contains(&Event::SaveGame));
}

/// On a stranded channel the badge's sound throws when it writes the
/// master volume (frame2.js:3735) after the badge was counted and
/// reached: no chat line, no `LAST_BADGE`, no save.
#[test]
fn a_stranded_channel_throws_after_the_badge_is_reached() {
    let mut state = custom_map();
    state.sound_mix.stranded_callback = true;
    let mut events = Events::default();
    assert_eq!(award_level_badge(&mut state, &mut events, &|| 1234.0), None);
    assert_eq!(
        state.exception,
        Some(Exception {
            script: "frame2.js",
            line: 3735,
        })
    );
    assert_eq!(state.badges.badge_reached.get(24), Some(&true));
    assert_eq!(state.respawn.last_badge.to_bits(), 0.0_f64.to_bits());
    assert_eq!(events.0, [Event::FullSoundOnStrandedChannel]);
}

/// Outside a match and a forced custom map no badge counts; in a match
/// badge 23 does, which counts only there.
#[test]
fn a_match_counts_its_own_badge() {
    let mut state = custom_map();
    state.force_custom_map = false;
    let mut events = Events::default();
    assert_eq!(
        award_level_badge(&mut state, &mut events, &|| 0.0),
        Some(())
    );
    assert!(events.0.is_empty());
    state.mp_mode = true;
    assert_eq!(
        award_level_badge(&mut state, &mut events, &|| 0.0),
        Some(())
    );
    assert_eq!(state.badges.badge_reached.get(23), Some(&true));
}
