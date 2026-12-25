//! The actions that bind a trigger to a key: its press (case 288) or its
//! release (case 289).
use crate::main_timeline::level_start::BindKey;
use crate::script_value::ScriptValue;
use crate::site::Site;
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
/// `parse_integer(A)` when pressed (288) or released (289). Neither
/// target is written back; the test of `Keyboard[B]` against
/// `undefined` leads to the empty statement `8;`. A name `Keyboard`
/// lacks gives the key `"undefined"`, which no key code reads; a name
/// of `Object.prototype` reads a method, whose source text the key
/// would be: it stops.
pub(crate) fn bind_key(game: &mut Game, action: Action, event: KeyEvent) -> Result<(), Stop> {
    let (test, store) = match event {
        KeyEvent::Down => (Site::BindKey1, Site::BindKey2),
        KeyEvent::Up => (Site::BindKey3, Site::BindKey4),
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
fn key_of(name: &TargetValue, line: Site) -> Result<BindKey, Stop> {
    let text = name.to_text().ok_or(Stop::Untranslated(line))?;
    if let Some(code) = crate::keyboard::key_code(&text) {
        return Ok(BindKey::Code(code));
    }
    if crate::sound_library::is_prototype_member(&text) {
        return Err(Stop::Untranslated(line));
    }
    Ok(BindKey::Undefined)
}
