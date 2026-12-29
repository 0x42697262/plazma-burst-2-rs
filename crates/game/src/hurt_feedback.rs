//! `hurt_my_player`: the local player was hurt. The red screen edges
//! (`stage["pb"+n]`) are [`crate::screen_edges`], also told to the
//! display as [`Event::HurtMyPlayer`]; the loop variable `hurt_i4`, the
//! low health warning `hpwarning` and whether the beep channel `hpbeepch`
//! is set are globals kept in [`HurtFeedback`], and the beeps are
//! [`Event::HpBeep`].
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State};
use crate::script_value::ScriptValue;
use crate::site::Site;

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
}

/// The globals of `hurt_my_player`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent globals of the original"
)]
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
    /// `hpbeepch!=null`: a `new SoundChannel()` where it is
    /// declared.
    pub has_beep_channel: bool,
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
            has_beep_channel: true,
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
                    feedback.has_beep_channel = true;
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
                                feedback.has_beep_channel = true;
                            }
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// The low-health beep's completion callback: the adapter has stopped and
/// cleared the finished channel; the callback clears the game's channel
/// flag, then repeats the beep only while the original conditions hold.
/// `None` where the original reads a missing local player.
pub fn handle_hp_beep(state: &mut State, world: &World, events: &mut Events) -> Option<()> {
    state.hurt_feedback.has_beep_channel = false;
    let is_gaming = crate::main_timeline::FrameLabel::from_frame(state.main_timeline_frame)
        == Some(crate::main_timeline::FrameLabel::Gaming);
    if !is_gaming {
        return Some(());
    }
    if !state.system_non_stop {
        return Some(());
    }
    if !state.hurt_feedback.hpwarning {
        return Some(());
    }
    let index = slot(state.mp_myid)?;
    let Some(player) = world.mens.get(index) else {
        return crate::thrown::throw(state, Site::HpBeepPlayer);
    };
    if !player.dead {
        if player.hea / player.hmax < state.hurt_feedback.hp_warn_max {
            if state.global_regen_speed != 0.0 && state.global_regen_delay < BEEP_REGEN_DELAY {
                events.push(Event::HpBeep(HpBeep::LowHealth));
                state.hurt_feedback.has_beep_channel = true;
            }
        } else {
            state.hurt_feedback.hpwarning = false;
        }
    }
    Some(())
}

/// `if(hpbeepch!=null){hpbeepch.stop();hpbeepch=null;}`.
fn stop_beep(feedback: &mut HurtFeedback, events: &mut Events) {
    if feedback.has_beep_channel {
        events.push(Event::HpBeep(HpBeep::Stop));
        feedback.has_beep_channel = false;
    }
}
