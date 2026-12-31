//! `hurt_my_player`: the local player was hurt. The red screen edges
//! (`stage["pb"+n]`) are [`crate::screen_edges`], also told to the
//! display as [`Event::HurtMyPlayer`]; the loop variable `hurt_i4`, the
//! low health warning `hpwarning` and the beep channel `hpbeepch` are
//! globals kept in [`HurtFeedback`], and the beeps are [`Event::HpBeep`].
//! The end of a beep's sound is a page task ([`end_beep`]): the death
//! beep's channel is disposed of, and the low health beep's listener
//! `handle_hp_beep` starts it again while the warning holds.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State};
use crate::script_value::ScriptValue;

/// `global_regen_delay` below which the low health beep plays.
const BEEP_REGEN_DELAY: f64 = 10.0;

/// A beep of the low health warning, on the channel `hpbeepch`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HpBeep {
    /// `hpbeepch.stop()`, then `hpbeepch=null`.
    Stop,
    /// The death beep `hp_dead.play(0,0,vol)`.
    Death,
    /// The low health beep `hp_warn.play(0,0,vol)`, which calls
    /// `handle_hp_beep` when it ends.
    LowHealth,
    /// The sound of the beep ended with no listener of its end: its
    /// channel is disposed of (`isPlaying` false, its update callback
    /// leaves the sound transform), and `hpbeepch` still holds it.
    Ended,
}

/// The channel `hpbeepch` holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeepChannel {
    /// `null`.
    Null,
    /// The `new SoundChannel()` it is declared with: not playing, and its
    /// `stop` does nothing.
    Silent,
    /// A beep that plays, and what its end does.
    Playing(BeepEnd),
    /// A beep whose sound ended and was disposed of: not playing, and its
    /// `stop` does nothing.
    Ended,
}

/// What the end of a playing beep's sound does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeepEnd {
    /// The channel holds no `SOUND_COMPLETE` listener: the sound's own
    /// `ended` listener disposes of it (the death beep).
    Disposes,
    /// The channel's `SOUND_COMPLETE` listener `handle_hp_beep` runs (the
    /// low health beep).
    HandlesHpBeep,
}

/// The globals of `hurt_my_player`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HurtFeedback {
    /// `psychoblood_mode`: 1 where it is declared, then the
    /// setting.
    pub psychoblood_mode: f64,
    /// `BEEP_ON_DEATH`: `true` where it is declared.
    pub beep_on_death: bool,
    /// `BEEP_ON_LOW_HEALTH`: `true` where it is declared.
    pub beep_on_low_health: bool,
    /// `hp_warn_max`: 0.5 where it is declared.
    pub hp_warn_max: f64,
    /// The loop variable `hurt_i4`, declared without a value.
    pub hurt_i4: ScriptValue,
    /// `hpwarning`: `false` where it is declared.
    pub hpwarning: bool,
    /// `hpbeepch`: a `new SoundChannel()` where it is declared.
    pub beep_channel: BeepChannel,
}

impl Default for HurtFeedback {
    fn default() -> Self {
        Self {
            psychoblood_mode: 1.0,
            beep_on_death: true,
            beep_on_low_health: true,
            hp_warn_max: 0.5,
            hurt_i4: ScriptValue::Undefined,
            hpwarning: false,
            beep_channel: BeepChannel::Silent,
        }
    }
}

/// The local player was hurt from `direction` with `power`: the screen
/// edges fade in, and the death or low health beep starts. `None` where
/// the local player is missing and the original throws.
///
/// # Quirk
/// `Sound.play` returns `undefined` when the page's audio cannot
/// start; this crate takes the beep as started, so `hpbeepch` is set
/// after a beep.
#[expect(
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    reason = "Keep the original nested tests"
)]
pub fn hurt_my_player(
    state: &mut State,
    world: &World,
    events: &mut Events,
    direction: (f64, f64),
    power: f64,
) -> Option<()> {
    let (horizontal, vertical) = direction;
    events.push(Event::HurtMyPlayer(horizontal, vertical, power));
    crate::screen_edges::show_hurt_edges(state, direction, power)?;
    let me = world.mens.get(slot(state.mp_myid)?)?;
    let feedback = &mut state.hurt_feedback;
    if me.hea <= 0.0 {
        if !me.dead {
            feedback.hpwarning = false;
            stop_beep(feedback, events);
            if !state.mp_spectator {
                if feedback.beep_on_death {
                    events.push(Event::HpBeep(HpBeep::Death));
                    feedback.beep_channel =
                        played(&state.sound_library, BEEP_SOUNDS.1, BeepEnd::Disposes);
                }
            }
        }
    } else {
        if feedback.beep_on_low_health {
            if me.hea / me.hmax < feedback.hp_warn_max {
                if !feedback.hpwarning {
                    feedback.hpwarning = true;
                    stop_beep(feedback, events);
                    if !state.mp_spectator {
                        if state.global_regen_speed != 0.0 {
                            if state.global_regen_delay < BEEP_REGEN_DELAY {
                                events.push(Event::HpBeep(HpBeep::LowHealth));
                                feedback.beep_channel = played(
                                    &state.sound_library,
                                    BEEP_SOUNDS.0,
                                    BeepEnd::HandlesHpBeep,
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// The library's ids of the low health beep and the death beep.
const BEEP_SOUNDS: (&str, &str) = ("hp_warn", "hp_dead");

/// `hpbeepch = sound.play(...)`: the channel where the sound's data is
/// decoded ([`crate::sound_library::SoundLibrary::plays`]), with `end`
/// (the low health beep's channel gets its listener only then); else
/// `null`.
fn played(library: &crate::sound_library::SoundLibrary, sound: &str, end: BeepEnd) -> BeepChannel {
    if library.plays(sound) {
        return BeepChannel::Playing(end);
    }
    BeepChannel::Null
}

/// `if(hpbeepch!=null){hpbeepch.stop();hpbeepch=null;}`.
fn stop_beep(feedback: &mut HurtFeedback, events: &mut Events) {
    if feedback.beep_channel != BeepChannel::Null {
        events.push(Event::HpBeep(HpBeep::Stop));
        feedback.beep_channel = BeepChannel::Null;
    }
}

/// The page task of the end of the beep's sound, which `hpbeepch` plays
/// (the death beep and the low health beep play on no other channel, and
/// each is stopped before the channel takes another): the sound's own
/// `ended` listener runs first, and disposes of a channel that holds no
/// `SOUND_COMPLETE` listener; then the channel's listener
/// `handle_hp_beep` runs. A channel that does not play has no sound to
/// end. `None` where `handle_hp_beep` throws.
///
/// # Quirk
/// The sound's own listener counts a channel's `SOUND_COMPLETE` listener
/// by the function's `length`: `handle_hp_beep` takes one parameter, so
/// the channel is not disposed of before it runs.
pub fn end_beep(state: &mut State, world: &World, events: &mut Events) -> Option<()> {
    match state.hurt_feedback.beep_channel {
        BeepChannel::Playing(BeepEnd::Disposes) => {
            events.push(Event::HpBeep(HpBeep::Ended));
            state.hurt_feedback.beep_channel = BeepChannel::Ended;
            Some(())
        }
        BeepChannel::Playing(BeepEnd::HandlesHpBeep) => handle_hp_beep(state, world, events),
        BeepChannel::Null | BeepChannel::Silent | BeepChannel::Ended => Some(()),
    }
}

/// `handle_hp_beep`, the low health beep's `SOUND_COMPLETE` listener: the
/// channel lets the listener go, stops and is dropped; then, in a running
/// level whose local player is alive while the warning holds, the beep
/// plays again below the warning's health share (unless the local player
/// spectates, regeneration is off or slower), and the warning ends
/// above it. `None` where the original throws: the local player is
/// missing.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn handle_hp_beep(state: &mut State, world: &World, events: &mut Events) -> Option<()> {
    stop_beep(&mut state.hurt_feedback, events);
    let is_gaming = crate::main_timeline::FrameLabel::from_frame(state.main_timeline_frame)
        == Some(crate::main_timeline::FrameLabel::Gaming);
    if !is_gaming || !state.system_non_stop || !state.hurt_feedback.hpwarning {
        return Some(());
    }
    let me = world.mens.get(slot(state.mp_myid)?)?;
    if me.dead {
        return Some(());
    }
    if me.hea / me.hmax < state.hurt_feedback.hp_warn_max {
        if !state.mp_spectator {
            if state.global_regen_speed != 0.0 {
                if state.global_regen_delay < BEEP_REGEN_DELAY {
                    events.push(Event::HpBeep(HpBeep::LowHealth));
                    state.hurt_feedback.beep_channel =
                        played(&state.sound_library, BEEP_SOUNDS.0, BeepEnd::HandlesHpBeep);
                }
            }
        }
    } else {
        state.hurt_feedback.hpwarning = false;
    }
    Some(())
}
