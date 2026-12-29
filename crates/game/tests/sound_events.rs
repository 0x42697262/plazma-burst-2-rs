//! Focused checks for the sound events and the low-health beep callback.
#![expect(
    clippy::float_cmp,
    reason = "The original compares these values exactly"
)]
#![expect(clippy::expect_used, reason = "Tests may expect a fixture to exist")]
use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, Player, Sound, State};
use pb2_game::gravitator_sound::SoundMix;
use pb2_game::hurt_feedback::{HpBeep, HurtFeedback, handle_hp_beep};
use pb2_game::integration::Gun;
use pb2_game::main_timeline::FrameLabel;
use pb2_game::positioned_sound::{
    Listing, SoundPlacement, full_sound_is_heard, place_sound, play_sound_full,
};

/// Muted and hidden positioned sounds do nothing and emit no event.
#[test]
fn positioned_sounds_are_silent_when_muted_or_hidden() {
    let mut state = State {
        sound_mix: SoundMix {
            nonmute: false,
            ..SoundMix::default()
        },
        ..State::default()
    };
    let mut events = Events::default();
    assert_eq!(
        place_sound(&mut state, &mut events, 0.0, 0.0, Listing::Listed),
        Some(SoundPlacement::Silent)
    );
    assert!(events.0.is_empty());
    state.sound_mix.nonmute = true;
    state.main_timeline.game_visible = false;
    assert_eq!(
        place_sound(&mut state, &mut events, 0.0, 0.0, Listing::Listed),
        Some(SoundPlacement::Silent)
    );
    assert!(events.0.is_empty());
}

/// A full sound is heard in a hidden menu, but not in a hidden game.
#[test]
fn full_sounds_follow_the_original_visibility_rule() {
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        main_timeline: pb2_game::main_timeline::MainTimeline {
            game_visible: false,
            ..pb2_game::main_timeline::MainTimeline::default()
        },
        ..State::default()
    };
    assert!(!full_sound_is_heard(&state));
    let mut events = Events::default();
    assert_eq!(
        play_sound_full(&mut state, &mut events, Sound::Chat),
        Some(())
    );
    assert!(events.0.is_empty());
    state.main_timeline_frame = FrameLabel::Menu.frame();
    assert!(full_sound_is_heard(&state));
    assert_eq!(
        play_sound_full(&mut state, &mut events, Sound::Chat),
        Some(())
    );
    assert_eq!(
        events.0,
        [Event::PlaySoundFull(
            Sound::Chat,
            state.sound_mix.master_volume
        )]
    );
}

/// A playing positioned event carries the mix computed at its call site.
#[test]
fn positioned_events_carry_their_transform() {
    let mut state = State {
        dist_to_face: 600.0,
        game_scale: 1.0,
        ..State::default()
    };
    let mut events = Events::default();
    assert!(matches!(
        place_sound(&mut state, &mut events, 400.0, 200.0, Listing::Listed),
        Some(SoundPlacement::Played(transform))
            if transform == pb2_game::positioned_sound::positioned_transform(&state, 400.0, 200.0)
                && transform.left_to_left == transform.right_to_right
    ));
    assert!(events.0.is_empty());
}

/// The finished low-health beep clears the warning at full health and
/// repeats only while the original conditions hold.
#[test]
fn low_health_beep_callback_updates_game_state() {
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        system_non_stop: true,
        hurt_feedback: HurtFeedback {
            hpwarning: true,
            has_beep_channel: true,
            ..HurtFeedback::default()
        },
        mp_myid: 0.0,
        global_regen_speed: 1.0,
        ..State::default()
    };
    let mut world = World {
        mens: vec![Player {
            hea: 75.0,
            hmax: 100.0,
            ..Player::default()
        }],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(handle_hp_beep(&mut state, &world, &mut events), Some(()));
    assert!(!state.hurt_feedback.hpwarning);
    assert!(!state.hurt_feedback.has_beep_channel);
    assert!(events.0.is_empty());

    world.mens.first_mut().expect("the local player").hea = 25.0;
    state.hurt_feedback.hpwarning = true;
    assert_eq!(handle_hp_beep(&mut state, &world, &mut events), Some(()));
    assert!(state.hurt_feedback.hpwarning);
    assert!(state.hurt_feedback.has_beep_channel);
    assert_eq!(events.0, [Event::HpBeep(HpBeep::LowHealth)]);
}

/// The beep callback still throws when the original would read a missing
/// local player.
#[test]
fn low_health_beep_callback_throws_for_a_missing_player() {
    let mut state = State {
        main_timeline_frame: FrameLabel::Gaming.frame(),
        system_non_stop: true,
        hurt_feedback: HurtFeedback {
            hpwarning: true,
            ..HurtFeedback::default()
        },
        mp_myid: 0.0,
        ..State::default()
    };
    let world = World::default();
    let mut events = Events::default();
    assert_eq!(handle_hp_beep(&mut state, &world, &mut events), None);
    assert_eq!(
        pb2_game::thrown::catch(&mut state).map(|exception| exception.site),
        Some(pb2_game::site::Site::HpBeepPlayer)
    );
}

/// A trigger's sound override lives on the gun and is the name later sound
/// events carry.
#[test]
fn a_gun_keeps_its_current_sound_source() {
    let mut gun = Gun {
        has_sound: true,
        ..Gun::default()
    };
    assert_eq!(gun.sound_name("wea_rifle"), Some("wea_rifle"));
    gun.sound = Some("custom_sound".to_owned());
    assert_eq!(gun.sound_name("wea_rifle"), Some("custom_sound"));
    gun.has_sound = false;
    assert_eq!(gun.sound_name("wea_rifle"), None);
}

/// A full sound's event keeps the master volume it read.
#[test]
fn full_sound_events_keep_their_volume() {
    let mut state = State {
        sound_mix: SoundMix {
            master_volume: 0.25,
            ..SoundMix::default()
        },
        ..State::default()
    };
    let mut events = Events::default();
    play_sound_full(&mut state, &mut events, Sound::Chat);
    assert_eq!(events.0, [Event::PlaySoundFull(Sound::Chat, 0.25)]);
}
