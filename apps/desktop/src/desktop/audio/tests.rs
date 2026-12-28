#![expect(clippy::float_cmp, reason = "Audio constants and samples are exact")]

use crate::desktop::audio::backend::{ChannelMix, OUTPUT_CHANNELS, OUTPUT_SAMPLE_RATE, StereoGain};
use crate::desktop::audio::library;
use crate::desktop::audio::{LowHealthState, MixView, SLOT_COUNT};
use pb2_game::contact::{Sound, VoiceList};
use pb2_game::gravitator_sound::SoundTransform;
use rodio::ChannelCount;
use rodio::buffer::SamplesBuffer;
use std::sync::{Arc, Mutex};

fn buffer(channels: u16, samples: Vec<f32>) -> SamplesBuffer {
    let channels = if channels == 1 {
        ChannelCount::MIN
    } else {
        OUTPUT_CHANNELS
    };
    SamplesBuffer::new(channels, OUTPUT_SAMPLE_RATE, samples)
}

#[test]
fn every_library_sound_has_a_local_asset() {
    let root = crate::desktop::settings::default_assets();
    for name in pb2_game::sound_library::LIBRARY_SOUNDS {
        assert!(
            library::sound_path(&root, name).is_file(),
            "missing sound asset {name}"
        );
    }
}

#[test]
fn every_voice_line_has_a_local_asset() {
    let root = crate::desktop::settings::default_assets();
    for voice in library::VOICES {
        for lines in [
            voice.death,
            voice.enemy_down,
            voice.enemy_spotted,
            voice.hurt,
            voice.dying,
        ] {
            for (name, _) in lines {
                assert!(
                    library::sound_path(&root, name).is_file(),
                    "missing voice asset {name}"
                );
            }
        }
    }
}

#[test]
fn custom_volumes_match_the_sound_list() {
    assert_eq!(library::custom_volume("shnade_offline"), 0.5);
    assert_eq!(library::custom_volume("wea_moonhawk_railgun"), 8.0);
    assert_eq!(library::custom_volume("hit_dmg3"), 7.0);
    assert_eq!(library::custom_volume("wea_rifle"), 1.0);
}

#[test]
fn sound_events_name_their_assets() {
    assert_eq!(library::sound_name(Sound::TeamSwitch), "team_switch");
    assert_eq!(library::sound_name(Sound::Psi1), "sou_blade_swing1");
    assert_eq!(library::sound_name(Sound::HitDamage3), "hit_dmg3");
    assert_eq!(library::sound_name(Sound::ShnadeOffline), "shnade_offline");
}

#[test]
fn voice_lines_keep_their_order_and_volume() {
    assert_eq!(library::VOICES.len(), 22);
    let Some(marine) = library::voice("marine") else {
        return;
    };
    assert_eq!(
        marine.lines(VoiceList::Death).first(),
        Some(&("hero_death1", 1.0))
    );
    let Some(proxy) = library::voice("proxy") else {
        return;
    };
    assert_eq!(
        proxy.lines(VoiceList::Hurt).get(9),
        Some(&("helm_proxy_hurt11", 1.0))
    );
    let Some(hexagon) = library::voice("hexagon") else {
        return;
    };
    assert_eq!(
        hexagon.lines(VoiceList::Hurt).get(3),
        Some(&("hexagon_pain4", 1.35))
    );
}

#[test]
fn mono_is_duplicated_to_both_ears() {
    let mix = Arc::new(Mutex::new(ChannelMix {
        volume: 0.5,
        left: 0.25,
        right: 0.75,
    }));
    let mut source = StereoGain::new(buffer(1, vec![1.0, -1.0]), mix);
    assert_eq!(source.next(), Some(0.125));
    assert_eq!(source.next(), Some(0.375));
    assert_eq!(source.next(), Some(-0.125));
    assert_eq!(source.next(), Some(-0.375));
    assert_eq!(source.next(), None);
}

#[test]
fn stereo_keeps_its_channels_apart() {
    let mix = Arc::new(Mutex::new(ChannelMix {
        volume: 1.0,
        left: 0.25,
        right: 0.75,
    }));
    let mut source = StereoGain::new(buffer(2, vec![1.0, -1.0]), mix);
    assert_eq!(source.next(), Some(0.25));
    assert_eq!(source.next(), Some(-0.75));
    assert_eq!(source.next(), None);
}

#[test]
fn positioned_volume_uses_the_two_ear_distances() {
    let view = MixView {
        horizontal: 0.0,
        vertical: 0.0,
        scale: 1.0,
        distance: 600.0,
        master_volume: 0.5,
        effects_volume: 0.5,
    };
    let centered = view.positioned(400.0, 200.0, 0.5);
    assert_eq!(centered.left_to_left, centered.right_to_right);
    assert!(centered.left_to_left > 0.8);
    let left = view.positioned(100.0, 200.0, 0.5);
    assert_eq!(left.left_to_left, 1.0);
    assert!(left.left_to_left > left.right_to_right);
    assert_eq!(left.volume, 0.5);
}

#[test]
fn full_sounds_use_the_plain_stereo_mix() {
    let transform = SoundTransform::new(0.25);
    assert_eq!(transform.left_to_left, 1.0);
    assert_eq!(transform.right_to_right, 1.0);
    assert_eq!(transform.volume, 0.25);
    assert_eq!(SLOT_COUNT, 22);
}

#[test]
fn low_health_beep_repeats_only_while_critical() {
    let critical = LowHealthState {
        is_gaming: true,
        system_non_stop: true,
        hpwarning: true,
        is_dead: false,
        health: 25.0,
        maximum_health: 100.0,
        hp_warn_max: 0.5,
        is_spectator: false,
        global_regen_speed: 1.0,
        global_regen_delay: 0.0,
    };
    assert!(critical.should_repeat());
    let healthy = LowHealthState {
        health: 75.0,
        ..critical
    };
    assert!(!healthy.should_repeat());
}
