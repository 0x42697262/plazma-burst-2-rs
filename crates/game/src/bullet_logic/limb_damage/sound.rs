//! The small callees of `apply_limb_damage_to_player` that leave the
//! simulation: the hit sound and a bot's health report.
use crate::contact::{Event, Events, Sound};

/// Frames of projectiles whose hits play no sound.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32436–32436
pub(crate) const SILENT_FRAMES: (f64, f64) = (29.0, 51.0);

/// `armored` of a character in metal armor.
///
/// Original: literal in `$НIТОT`, game/scripts/frame2.js:6884–6884
const METAL_ARMOR: f64 = 2.0;

/// The kind of hit sound, the fourth argument of `sim_hit_sound`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HitSound {
    /// 0: a bullet's hit.
    Bullet,
    /// 1: a reflected projectile's hit, which sounds as a sword's.
    Sword,
    /// 2: no sound.
    Silent,
}

/// `sim_hit_sound`: the sound of a hit at `position` on a character with
/// armor `armored`, metal for metal armor. `None` where `play_sound`
/// throws ([`crate::positioned_sound::place_sound`]).
///
/// Original: `$НIТОT`, game/scripts/frame2.js:6880–6894
pub(crate) fn sim_hit_sound(
    state: &mut crate::contact::State,
    events: &mut Events,
    armored: f64,
    position: (f64, f64),
    kind: HitSound,
) -> Option<()> {
    let (horizontal, vertical) = position;
    if kind != HitSound::Silent {
        if armored == METAL_ARMOR {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::MetalHit,
                horizontal,
                vertical,
            )?;
        } else if kind == HitSound::Sword {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::BloodHitSword,
                horizontal,
                vertical,
            )?;
        } else {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::BloodHit,
                horizontal,
                vertical,
            )?;
        }
    }
    Some(())
}

/// `mc.$pHсоH()`: a timer sends this bot's health to the server 200 ms
/// later, cancelling the one waiting; only the network message and the
/// closure's own handle `$оHoНO` change.
///
/// Original: `$pHсоH`, game/scripts/frame2.js:8204–8226
pub(crate) fn report_health(events: &mut Events, character: f64) {
    events.push(Event::ReportBotHealth(character));
}
