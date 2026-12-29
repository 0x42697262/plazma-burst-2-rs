#![expect(clippy::float_cmp, reason = "Audio constants and samples are exact")]
#![expect(clippy::expect_used, reason = "Tests may expect a voice to exist")]

use crate::desktop::audio::backend::{ChannelMix, OUTPUT_CHANNELS, SharedMix, StereoGain};
use crate::desktop::audio::library;
use crate::desktop::audio::{SLOT_COUNT, source_transform, voice_transform};
use pb2_game::contact::{Sound, VoiceList};
use pb2_game::gravitator_sound::SoundTransform;
use rodio::buffer::SamplesBuffer;
use rodio::{ChannelCount, SampleRate};
use std::num::NonZero;
use std::sync::Arc;

fn sample_rate() -> SampleRate {
    SampleRate::new(44_100).unwrap_or(NonZero::<u32>::MIN)
}

fn buffer(channels: u16, samples: Vec<f32>) -> SamplesBuffer {
    let channels = if channels == 1 {
        ChannelCount::MIN
    } else {
        OUTPUT_CHANNELS
    };
    SamplesBuffer::new(channels, sample_rate(), samples)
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
fn looping_override_sounds_use_their_ogg_files() {
    let root = crate::desktop::settings::default_assets();
    for name in ["am_base", "am_wind", "gravitator2"] {
        assert_eq!(
            library::sound_path(&root, name),
            root.join("audio_overrides").join(format!("{name}.ogg"))
        );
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
    let marine = library::voice("marine").expect("the marine voice");
    assert_eq!(
        marine.lines(VoiceList::Death).first(),
        Some(&("hero_death1", 1.0))
    );
    let proxy = library::voice("proxy").expect("the proxy voice");
    assert_eq!(
        proxy.lines(VoiceList::Hurt).get(9),
        Some(&("helm_proxy_hurt11", 1.0))
    );
    let hexagon = library::voice("hexagon").expect("the hexagon voice");
    assert_eq!(
        hexagon.lines(VoiceList::Hurt).get(3),
        Some(&("hexagon_pain4", 1.35))
    );
}

#[test]
fn mono_is_duplicated_to_both_ears() {
    let mix = Arc::new(SharedMix::new(ChannelMix {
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
    let mix = Arc::new(SharedMix::new(ChannelMix {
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
fn full_sounds_use_the_plain_stereo_mix() {
    let transform = SoundTransform::new(0.25);
    assert_eq!(transform.left_to_left, 1.0);
    assert_eq!(transform.right_to_right, 1.0);
    assert_eq!(transform.volume, 0.25);
    assert_eq!(SLOT_COUNT, 22);
}

#[test]
fn voice_lines_apply_their_custom_volume_twice() {
    let transform = voice_transform(SoundTransform::new(0.5), 0.81);
    assert_eq!(transform.volume, 0.5 * 0.81 * 1.5 * 0.81);
}

#[test]
fn trigger_defined_sources_keep_their_transform_volume() {
    let transform = SoundTransform::new(0.5);
    assert_eq!(
        source_transform("hit_dmg3", transform, true).volume,
        0.5 * 7.0
    );
    assert_eq!(source_transform("hit_dmg3", transform, false).volume, 0.5);
}
