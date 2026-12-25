//! The hit sounds of the setting `HIT_SOUNDS`: the local player's damage
//! of a frame adds up in `hit_frame_damage` and its frags queue in
//! `hit_frags`; once a frame `damage_sound_logic` plays the damage sound
//! by its size and one queued frag sound at a time.
use crate::contact::{Event, Events, Sound, State};
use alloc::vec::Vec;

/// Damage of a frame at or above which the loudest and the middle hit
/// sounds play.
const DAMAGE_STEPS: (f64, f64) = (100.0, 50.0);

/// Ticks between two frag sounds.
const FRAG_INTERVAL: f64 = 15.0;

/// Milliseconds after which a frag sound plays.
const FRAG_DELAY: f64 = 500.0;

/// The hit sounds' setting and accumulators.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HitSounds {
    /// The setting `HIT_SOUNDS`: 0 where it is declared, saved with the
    /// settings.
    pub hit_sounds: f64,
    /// `hit_frame_damage`: 0 where it is declared.
    pub hit_frame_damage: f64,
    /// `hit_frags`, the characters whose frag sound waits, by index:
    /// `[]` where it is declared.
    pub hit_frags: Vec<f64>,
    /// `hit_frags_timer`: 0 where it is declared.
    pub hit_frags_timer: f64,
    /// `cleared`, a global never declared that the logic sets to
    /// `null` and nothing reads: whether it was set.
    pub cleared: bool,
}

/// `damage_report`: the local player's damage of a hit adds to the
/// frame's.
pub fn damage_report(state: &mut State, damage: f64) {
    if state.hit_sound.hit_sounds > 0.0 {
        state.hit_sound.hit_frame_damage += damage;
    }
}

/// The end of `frag_report`: a frag of the character `target` queues its
/// sound once.
///
/// `indexOf` compares with `===`, as `contains` does.
pub fn queue_frag(state: &mut State, target: f64) {
    if state.hit_sound.hit_sounds > 0.0 && !state.hit_sound.hit_frags.contains(&target) {
        state.hit_sound.hit_frags.push(target);
    }
}

/// Play the frame's hit sound and the next frag sound. `None` where the
/// hit sound throws ([`crate::positioned_sound::play_sound_full`]).
pub fn damage_sound_logic(state: &mut State, events: &mut Events, gspeed: f64) -> Option<()> {
    let sounds = &mut state.hit_sound;
    if sounds.hit_sounds > 0.0 {
        sounds.cleared = true;
        if sounds.hit_frags_timer > 0.0 {
            sounds.hit_frags_timer -= gspeed;
        } else if !sounds.hit_frags.is_empty() {
            sounds.hit_frags.remove(0);
            sounds.hit_frags_timer = FRAG_INTERVAL;
            events.push(Event::PlaySoundFullLater(Sound::HitFrag, FRAG_DELAY));
        }
        if sounds.hit_frame_damage > 0.0 {
            let (loudest, middle) = DAMAGE_STEPS;
            let damage = sounds.hit_frame_damage;
            if damage >= loudest {
                crate::positioned_sound::play_sound_full(state, events, Sound::HitDamage3)?;
            } else if damage >= middle {
                crate::positioned_sound::play_sound_full(state, events, Sound::HitDamage2)?;
            } else {
                crate::positioned_sound::play_sound_full(state, events, Sound::HitDamage)?;
            }
            state.hit_sound.hit_frame_damage = 0.0;
        }
    }
    Some(())
}
