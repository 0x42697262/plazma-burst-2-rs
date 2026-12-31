//! Hand-built checks of the end of the beep's sound: the death beep's
//! channel is disposed of, and the low health beep's listener
//! `handle_hp_beep` drops the channel and plays the beep again while the
//! warning holds, or ends the warning.
#![cfg(feature = "physics")]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, Player, State};
use pb2_game::hurt_feedback::{BeepChannel, BeepEnd, HpBeep, HurtFeedback, end_beep};
use pb2_game::main_timeline::FrameLabel;

/// A running level whose local player has `health` of 100, with the low
/// health warning on and the beep's channel `channel`.
fn level(health: f64, channel: BeepChannel) -> (State, World) {
    let state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        system_non_stop: true,
        global_regen_speed: 1.0,
        global_regen_delay: 0.0,
        hurt_feedback: HurtFeedback {
            hpwarning: true,
            beep_channel: channel,
            ..HurtFeedback::default()
        },
        ..State::default()
    };
    let world = World {
        mens: vec![Player {
            hea: health,
            hmax: 100.0,
            ..Player::default()
        }],
        ..World::default()
    };
    (state, world)
}

/// The beep events of `events`.
fn beeps(events: &Events) -> Vec<HpBeep> {
    events
        .0
        .iter()
        .filter_map(|event| match event {
            Event::HpBeep(beep) => Some(*beep),
            _ => None,
        })
        .collect()
}

/// The death beep's end disposes of its channel, which `hpbeepch` keeps.
#[test]
fn the_death_beep_ends_disposed_of() {
    let (mut state, world) = level(0.0, BeepChannel::Playing(BeepEnd::Disposes));
    let mut events = Events::default();
    assert_eq!(end_beep(&mut state, &world, &mut events), Some(()));
    assert_eq!(state.hurt_feedback.beep_channel, BeepChannel::Ended);
    assert_eq!(beeps(&events), vec![HpBeep::Ended]);
}

/// Below the warning's share the low health beep plays again.
#[test]
fn the_low_health_beep_plays_again_below_the_share() {
    let (mut state, world) = level(20.0, BeepChannel::Playing(BeepEnd::HandlesHpBeep));
    let mut events = Events::default();
    assert_eq!(end_beep(&mut state, &world, &mut events), Some(()));
    assert_eq!(
        state.hurt_feedback.beep_channel,
        BeepChannel::Playing(BeepEnd::HandlesHpBeep)
    );
    assert_eq!(beeps(&events), vec![HpBeep::Stop, HpBeep::LowHealth]);
    assert!(state.hurt_feedback.hpwarning);
}

/// At or above the share the channel is dropped and the warning ends.
#[test]
fn the_warning_ends_above_the_share() {
    let (mut state, world) = level(50.0, BeepChannel::Playing(BeepEnd::HandlesHpBeep));
    let mut events = Events::default();
    assert_eq!(end_beep(&mut state, &world, &mut events), Some(()));
    assert_eq!(state.hurt_feedback.beep_channel, BeepChannel::Null);
    assert_eq!(beeps(&events), vec![HpBeep::Stop]);
    assert!(!state.hurt_feedback.hpwarning);
}

/// A spectator, slow regeneration or regeneration off play no beep
/// again; the warning stays.
#[test]
fn no_beep_again_for_a_spectator_or_slow_regeneration() {
    for change in [
        |state: &mut State| state.mp_spectator = true,
        |state: &mut State| state.global_regen_speed = 0.0,
        |state: &mut State| state.global_regen_delay = 10.0,
    ] {
        let (mut state, world) = level(20.0, BeepChannel::Playing(BeepEnd::HandlesHpBeep));
        change(&mut state);
        let mut events = Events::default();
        assert_eq!(end_beep(&mut state, &world, &mut events), Some(()));
        assert_eq!(state.hurt_feedback.beep_channel, BeepChannel::Null);
        assert_eq!(beeps(&events), vec![HpBeep::Stop]);
        assert!(state.hurt_feedback.hpwarning);
    }
}

/// Outside a running level, while paused, without the warning or with
/// the local player dead, the channel is only dropped.
#[test]
fn only_dropped_outside_a_running_level_or_when_dead() {
    for change in [
        |state: &mut State, _: &mut World| {
            state.main_timeline_frame = FrameLabel::Loading.frame();
        },
        |state: &mut State, _: &mut World| state.system_non_stop = false,
        |state: &mut State, _: &mut World| state.hurt_feedback.hpwarning = false,
        |_: &mut State, world: &mut World| {
            if let Some(player) = world.mens.first_mut() {
                player.dead = true;
            }
        },
    ] {
        let (mut state, mut world) = level(60.0, BeepChannel::Playing(BeepEnd::HandlesHpBeep));
        let warning = state.hurt_feedback.hpwarning;
        change(&mut state, &mut world);
        let warning = warning && state.hurt_feedback.hpwarning;
        let mut events = Events::default();
        assert_eq!(end_beep(&mut state, &world, &mut events), Some(()));
        assert_eq!(state.hurt_feedback.beep_channel, BeepChannel::Null);
        assert_eq!(beeps(&events), vec![HpBeep::Stop]);
        assert_eq!(state.hurt_feedback.hpwarning, warning);
    }
}

/// With the warning on and no local player, the listener throws.
#[test]
fn a_missing_local_player_throws() {
    let (mut state, mut world) = level(20.0, BeepChannel::Playing(BeepEnd::HandlesHpBeep));
    world.mens.clear();
    let mut events = Events::default();
    assert_eq!(end_beep(&mut state, &world, &mut events), None);
}

/// A channel that plays nothing has no sound to end.
#[test]
fn a_silent_channel_has_nothing_to_end() {
    for channel in [BeepChannel::Null, BeepChannel::Silent, BeepChannel::Ended] {
        let (mut state, world) = level(20.0, channel);
        let mut events = Events::default();
        assert_eq!(end_beep(&mut state, &world, &mut events), Some(()));
        assert_eq!(state.hurt_feedback.beep_channel, channel);
        assert!(events.0.is_empty());
    }
}

/// Where the low health beep's sound has no decoded data, its `play`
/// gives no channel: `hpbeepch` is `null` and holds no listener, so no
/// end of its sound runs `handle_hp_beep`.
#[test]
fn a_beep_whose_sound_is_not_decoded_gives_no_channel() {
    let (mut state, world) = level(10.0, BeepChannel::Playing(BeepEnd::HandlesHpBeep));
    state.sound_library.pending.insert(String::from("hp_warn"));
    let mut events = Events::default();
    assert_eq!(end_beep(&mut state, &world, &mut events), Some(()));
    assert_eq!(state.hurt_feedback.beep_channel, BeepChannel::Null);
    assert_eq!(beeps(&events), vec![HpBeep::Stop, HpBeep::LowHealth]);
    let mut later = Events::default();
    assert_eq!(end_beep(&mut state, &world, &mut later), Some(()));
    assert!(beeps(&later).is_empty());
}
