//! The hint bar `hint_bar`: a new hint `current_hint` fades the bar out,
//! swaps its text and fades it in with a sound; while shown, its text
//! pulses with the global `pitimer`.
use crate::contact::{Events, Sound, State};
use crate::script_value::ScriptValue;
use alloc::string::String;
use core::f64::consts::PI;
use pb2_js_number::js_sin;

/// Step of the bar's fade per frame.
const FADE_STEP: f64 = 0.1;

/// The bar's opacity when faded in, and when it starts fading in.
const OPACITY: (f64, f64) = (1.0, 0.0);

/// The text's pulse: middle opacity, swing, and the step of `pitimer`.
const PULSE: (f64, f64, f64) = (0.8, 0.2, 0.1);

/// `Math.PI*2`, the turn after which `pitimer` wraps.
const TURN: f64 = 2.0;

/// `no_hint`, no hint.
const NO_HINT: &str = "";

/// The hint bar and its globals.
#[derive(Debug, Clone, PartialEq)]
pub struct Hint {
    /// The hint to show, `current_hint`: `""` where it is declared.
    pub current_hint: String,
    /// The hint the bar holds, `shown_hint`: `""` where it is
    /// declared.
    pub shown_hint: String,
    /// The bar is shown, `visible`; hidden at a level start.
    pub visible: bool,
    /// The bar's opacity `alpha`, a data field: `true` at a level
    /// start, then numbers.
    pub alpha: ScriptValue,
    /// Opacity of the bar's text `txt`.
    pub text_alpha: f64,
    /// The bar's text `txt.htmlText` as its field `_htmlText` holds it:
    /// `null` (`None`) until set.
    pub text: Option<String>,
    /// `pitimer`: 0 where it is declared.
    pub pitimer: f64,
}

impl Default for Hint {
    /// A display object starts shown and opaque.
    fn default() -> Self {
        Self {
            current_hint: String::new(),
            shown_hint: String::new(),
            visible: true,
            alpha: ScriptValue::Number(1.0),
            text_alpha: 1.0,
            text: None,
            pitimer: 0.0,
        }
    }
}

/// Fade the bar toward the current hint and pulse its text. `None` where
/// its sound throws ([`crate::positioned_sound::play_sound_full`]).
///
/// The empty branch for no hint goes straight to the pulse, the
/// statement after the `if`.
pub fn update_hint(state: &mut State, events: &mut Events) -> Option<()> {
    let (faded_in, faded_out) = OPACITY;
    if state.hint.shown_hint == state.hint.current_hint {
        let is_empty = state.hint.current_hint == NO_HINT;
        if is_empty {
            pulse_text(&mut state.hint);
            return Some(());
        }
        let hint = &mut state.hint;
        if hint.visible {
            if hint.alpha.to_number() < faded_in {
                hint.alpha = ScriptValue::Number(hint.alpha.to_number() + FADE_STEP);
            }
        } else {
            hint.visible = true;
            hint.alpha = ScriptValue::Number(faded_out);
            crate::positioned_sound::play_sound_full(state, events, Sound::HintAppear)?;
        }
    } else if state.hint.visible {
        if state.hint.alpha.to_number() >= faded_in {
            crate::positioned_sound::play_sound_full(state, events, Sound::HintDisappear)?;
        }
        let hint = &mut state.hint;
        if hint.alpha.to_number() > faded_out {
            hint.alpha = ScriptValue::Number(hint.alpha.to_number() - FADE_STEP);
        } else {
            hint.visible = false;
        }
    } else {
        let hint = &mut state.hint;
        hint.shown_hint.clone_from(&hint.current_hint);
        hint.text = Some(hint.current_hint.clone());
    }
    pulse_text(&mut state.hint);
    Some(())
}

/// The shown bar's text pulses.
fn pulse_text(hint: &mut Hint) {
    if hint.visible {
        let (middle, swing, step) = PULSE;
        hint.text_alpha = middle + js_sin(hint.pitimer) * swing;
        hint.pitimer += step;
        if hint.pitimer > PI * TURN {
            hint.pitimer -= PI * TURN;
        }
    }
}
