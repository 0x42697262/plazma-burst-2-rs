//! `hurt_my_player` (`$1ОHоОА`, frame2.js:15581–15708): the local player
//! was hurt. The red screen edges (`stage["pb"+n]`) are the display's
//! [`Event::HurtMyPlayer`]; the loop variable `hurt_i4`, the low health
//! warning `hpwarning` and whether the beep channel `hpbeepch` is set are
//! globals kept in [`HurtFeedback`], and the beeps are [`Event::HpBeep`].
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State};
use crate::script_value::ScriptValue;

/// `psychoblood_mode` values that fade the four screen edges in a little.
///
/// Original: literals in `$1ОHоОА`, game/scripts/frame2.js:15586–15586
const SOFT_MODES: (f64, f64) = (1.0, 3.0);

/// `psychoblood_mode` value that fades the hit edge in strongly.
///
/// Original: literal in `$1ОHоОА`, game/scripts/frame2.js:15613–15613
const STRONG_MODE: f64 = 2.0;

/// Screen edges, and the edges with the full screen overlay.
///
/// Original: literals in `$1ОHоОА`, game/scripts/frame2.js:15603, 15632
const EDGES: (f64, f64) = (4.0, 5.0);

/// `global_regen_delay` below which the low health beep plays.
///
/// Original: literal in `$1ОHоОА`, game/scripts/frame2.js:15691–15691
const BEEP_REGEN_DELAY: f64 = 10.0;

/// A beep of the low health warning, on the channel `hpbeepch`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HpBeep {
    /// `hpbeepch.stop()`, then `hpbeepch=null`.
    Stop,
    /// The death beep `$ОАcрcМ.play(0,0,vol)` (frame2.js:15672).
    Death,
    /// The low health beep `$MOHTT.play(0,0,vol)`, which calls
    /// `handle_hp_beep` (`$cНOМH`, 4911) when it ends (15693–15696).
    LowHealth,
}

/// The globals of `hurt_my_player`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent globals of the original"
)]
pub struct HurtFeedback {
    /// `psychoblood_mode` (`$АTO10`): 1 where it is declared
    /// (frame2.js:1137), then the setting (2877).
    pub psychoblood_mode: f64,
    /// `BEEP_ON_DEATH`: `true` where it is declared (frame2.js:2429).
    pub beep_on_death: bool,
    /// `BEEP_ON_LOW_HEALTH`: `true` where it is declared (frame2.js:2437).
    pub beep_on_low_health: bool,
    /// `hp_warn_max` (`$oоMеM`): 0.5 where it is declared (frame2.js:4095).
    pub hp_warn_max: f64,
    /// The loop variable `hurt_i4` (`$рOрlоI`), declared without a value
    /// (frame2.js:15580).
    pub hurt_i4: ScriptValue,
    /// `hpwarning` (`$pe0AТ`): `false` where it is declared (4093).
    pub hpwarning: bool,
    /// `hpbeepch!=null`: a `new SoundChannel()` where it is declared
    /// (4094).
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
/// Original: `$1ОHоОА`, game/scripts/frame2.js:15581–15708
/// Flash: `HurtMyPlayer`
///
/// # Quirk
/// `Sound.play` returns `undefined` when the page's audio cannot start
/// (game/scripts/libs/audio.js:217–243); this crate takes the beep as
/// started, so `hpbeepch` is set after a beep.
#[expect(
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and exact comparisons"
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
    let (first_soft, second_soft) = SOFT_MODES;
    let (edges, edges_and_overlay) = EDGES;
    let feedback = &mut state.hurt_feedback;
    let mode = feedback.psychoblood_mode;
    if mode == first_soft || mode == second_soft {
        feedback.hurt_i4 = count_edges(edges);
    } else if mode == STRONG_MODE {
        if state.screen_effects {
            feedback.hurt_i4 = count_edges(edges_and_overlay);
        } else {
            feedback.hurt_i4 = count_edges(edges);
        }
    }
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

/// `for(hurt_i4=0;hurt_i4<count;hurt_i4++)` over the edge clips, whose
/// fades are the display's: `hurt_i4` ends at `count`.
///
/// Original: loops in `$1ОHоОА`, game/scripts/frame2.js:15603–15610,
/// 15632–15637 and 15641–15646
fn count_edges(count: f64) -> ScriptValue {
    let mut edge = 0.0;
    while edge < count {
        edge += 1.0;
    }
    ScriptValue::Number(edge)
}

/// `if(hpbeepch!=null){hpbeepch.stop();hpbeepch=null;}`.
///
/// Original: blocks in `$1ОHоОА`, game/scripts/frame2.js:15664–15668 and
/// 15683–15687
fn stop_beep(feedback: &mut HurtFeedback, events: &mut Events) {
    if feedback.has_beep_channel {
        events.push(Event::HpBeep(HpBeep::Stop));
        feedback.has_beep_channel = false;
    }
}
