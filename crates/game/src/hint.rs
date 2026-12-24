//! The hint bar `$Oc0TT` (frame2.js:41983–42026): a new hint `current_hint`
//! fades the bar out, swaps its text and fades it in with a sound; while
//! shown, its text pulses with the global `pitimer`.
use crate::contact::{Events, Sound, State};
use crate::script_value::ScriptValue;
use alloc::string::String;
use core::f64::consts::PI;
use pb2_js_number::js_sin;

/// Step of the bar's fade per frame.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41992, 42010
const FADE_STEP: f64 = 0.1;

/// The bar's opacity when faded in, and when it starts fading in.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41991, 41997, 42006, 42009
const OPACITY: (f64, f64) = (1.0, 0.0);

/// The text's pulse: middle opacity, swing, and the step of `pitimer`.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:42022–42023
const PULSE: (f64, f64, f64) = (0.8, 0.2, 0.1);

/// `Math.PI*2`, the turn after which `pitimer` wraps.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:42024–42025
const TURN: f64 = 2.0;

/// `$Аcle`, no hint.
///
/// Original: `$Аcle` in `$cHIIH`, game/scripts/frame2.js:41985–41985
const NO_HINT: &str = "";

/// The hint bar and its globals.
#[derive(Debug, Clone, PartialEq)]
pub struct Hint {
    /// The hint to show, `current_hint` (`$ТH0pp`): `""` where it is
    /// declared (frame2.js:1342).
    pub current_hint: String,
    /// The hint the bar holds, `$oIlТ1`: `""` where it is declared
    /// (frame2.js:1343).
    pub shown_hint: String,
    /// The bar is shown, `visible`; hidden at a level start
    /// (frame18.js:109).
    pub visible: bool,
    /// The bar's opacity `alpha`, a data field: `true` at a level start
    /// (frame18.js:110), then numbers.
    pub alpha: ScriptValue,
    /// Opacity of the bar's text `txt`.
    pub text_alpha: f64,
    /// The bar's text `txt.htmlText` as its field `_htmlText` holds it:
    /// `null` (`None`) until set.
    pub text: Option<String>,
    /// `pitimer` (`$АTIo1`): 0 where it is declared (frame2.js:1344).
    pub pitimer: f64,
}

impl Default for Hint {
    /// A display object starts shown and opaque (game/scripts/flash.js:666,
    /// 695).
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
/// The empty branch for no hint (41985–41987) goes straight to the
/// pulse, the statement after the `if`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41983–42019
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
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:42020–42026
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
