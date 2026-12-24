//! The actions that bind a trigger to a key: its press (case 288) or its
//! release (case 289).
use crate::main_timeline::level_start::BindKey;
use crate::script_value::ScriptValue;
use crate::trigger::target::{Side, TargetValue, read};
use crate::trigger::{Action, Game, Stop};

/// Which of the key's events a case binds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyEvent {
    /// A press: `trigger_to_key_binds_down`.
    Down,
    /// A release: `trigger_to_key_binds_up`.
    Up,
}

/// Cases 288 and 289: the key `Keyboard[B]` names runs trigger
/// `$eАеА0(A)` when pressed (288) or released (289). Neither target is
/// written back; the test of `Keyboard[B]` against `undefined` leads to
/// the empty statement `8;`. A name `Keyboard` lacks gives the key
/// `"undefined"`, which no key code reads; a name of `Object.prototype`
/// reads a method, whose source text the key would be: it stops.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3807–3822
pub(crate) fn bind_key(game: &mut Game, action: Action, event: KeyEvent) -> Result<(), Stop> {
    let (test, store) = match event {
        KeyEvent::Down => (3809, 3812),
        KeyEvent::Up => (3817, 3820),
    };
    let name = read(game.level, action, Side::Second, test)?;
    let key = key_of(&name, store)?;
    let trigger = match read(game.level, action, Side::First, store)?.parse_integer() {
        TargetValue::Number(number) => ScriptValue::Number(number),
        TargetValue::Undefined => ScriptValue::Undefined,
        TargetValue::Text(_) | TargetValue::Method => return Err(Stop::Untranslated(store)),
    };
    let start = &mut game.state.main_timeline.level_start;
    let binds = match event {
        KeyEvent::Down => &mut start.trigger_to_key_binds_down,
        KeyEvent::Up => &mut start.trigger_to_key_binds_up,
    };
    match binds.iter_mut().find(|(bound, _)| *bound == key) {
        Some((_, value)) => *value = trigger,
        None => binds.push((key, trigger)),
    }
    Ok(())
}

/// The property key `Keyboard[name]` gives: a key code, or `"undefined"`.
fn key_of(name: &TargetValue, line: u32) -> Result<BindKey, Stop> {
    let text = name.to_text().ok_or(Stop::Untranslated(line))?;
    if let Some(code) = crate::keyboard::key_code(&text) {
        return Ok(BindKey::Code(code));
    }
    if crate::sound_library::is_prototype_member(&text) {
        return Err(Stop::Untranslated(line));
    }
    Ok(BindKey::Undefined)
}
