//! The browser's `keyCode` of each key, which the page's key handlers
//! ([`pb2_game::page::input`]) pass to the game: the US layout's codes
//! of the physical key, as Chrome gives them.
use winit::keyboard::KeyCode;

/// The `keyCode` of the letter keys from `KeyA`, in order.
const LETTERS: [KeyCode; 26] = [
    KeyCode::KeyA,
    KeyCode::KeyB,
    KeyCode::KeyC,
    KeyCode::KeyD,
    KeyCode::KeyE,
    KeyCode::KeyF,
    KeyCode::KeyG,
    KeyCode::KeyH,
    KeyCode::KeyI,
    KeyCode::KeyJ,
    KeyCode::KeyK,
    KeyCode::KeyL,
    KeyCode::KeyM,
    KeyCode::KeyN,
    KeyCode::KeyO,
    KeyCode::KeyP,
    KeyCode::KeyQ,
    KeyCode::KeyR,
    KeyCode::KeyS,
    KeyCode::KeyT,
    KeyCode::KeyU,
    KeyCode::KeyV,
    KeyCode::KeyW,
    KeyCode::KeyX,
    KeyCode::KeyY,
    KeyCode::KeyZ,
];

/// The `keyCode` of `KeyA`.
const FIRST_LETTER: u32 = 65;

/// The digit keys from `Digit0`, in order.
const DIGITS: [KeyCode; 10] = [
    KeyCode::Digit0,
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

/// The `keyCode` of `Digit0`.
const FIRST_DIGIT: u32 = 48;

/// The number pad's digit keys from `Numpad0`, in order.
const NUMPAD_DIGITS: [KeyCode; 10] = [
    KeyCode::Numpad0,
    KeyCode::Numpad1,
    KeyCode::Numpad2,
    KeyCode::Numpad3,
    KeyCode::Numpad4,
    KeyCode::Numpad5,
    KeyCode::Numpad6,
    KeyCode::Numpad7,
    KeyCode::Numpad8,
    KeyCode::Numpad9,
];

/// The `keyCode` of `Numpad0`.
const FIRST_NUMPAD_DIGIT: u32 = 96;

/// The position of `key` in `keys`, added to `first`.
fn in_row(keys: &[KeyCode], first: u32, key: KeyCode) -> Option<u32> {
    let position = keys.iter().position(|each| *each == key)?;
    Some(first + u32::try_from(position).ok()?)
}

/// The browser's `keyCode` of a key, as the handlers compare it.
pub(crate) fn key_code(key: KeyCode) -> Option<u32> {
    if let Some(code) = in_row(&LETTERS, FIRST_LETTER, key)
        .or_else(|| in_row(&DIGITS, FIRST_DIGIT, key))
        .or_else(|| in_row(&NUMPAD_DIGITS, FIRST_NUMPAD_DIGIT, key))
    {
        return Some(code);
    }
    let code = match key {
        KeyCode::Backspace => 8,
        KeyCode::Tab => 9,
        KeyCode::Enter | KeyCode::NumpadEnter => 13,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => 16,
        KeyCode::ControlLeft | KeyCode::ControlRight => 17,
        KeyCode::AltLeft | KeyCode::AltRight => 18,
        KeyCode::Pause => 19,
        KeyCode::CapsLock => 20,
        KeyCode::Escape => 27,
        KeyCode::Space => 32,
        KeyCode::PageUp => 33,
        KeyCode::PageDown => 34,
        KeyCode::End => 35,
        KeyCode::Home => 36,
        KeyCode::ArrowLeft => 37,
        KeyCode::ArrowUp => 38,
        KeyCode::ArrowRight => 39,
        KeyCode::ArrowDown => 40,
        KeyCode::Insert => 45,
        KeyCode::Delete => 46,
        KeyCode::NumpadMultiply => 106,
        KeyCode::NumpadAdd => 107,
        KeyCode::NumpadSubtract => 109,
        KeyCode::NumpadDecimal => 110,
        KeyCode::NumpadDivide => 111,
        KeyCode::F1 => 112,
        KeyCode::F2 => 113,
        KeyCode::F3 => 114,
        KeyCode::F4 => 115,
        KeyCode::F5 => 116,
        KeyCode::F6 => 117,
        KeyCode::F7 => 118,
        KeyCode::F8 => 119,
        KeyCode::F9 => 120,
        KeyCode::F10 => 121,
        KeyCode::F11 => 122,
        KeyCode::F12 => 123,
        KeyCode::NumLock => 144,
        KeyCode::ScrollLock => 145,
        KeyCode::Semicolon => 186,
        KeyCode::Equal => 187,
        KeyCode::Comma => 188,
        KeyCode::Minus => 189,
        KeyCode::Period => 190,
        KeyCode::Slash => 191,
        KeyCode::Backquote => 192,
        KeyCode::BracketLeft => 219,
        KeyCode::Backslash => 220,
        KeyCode::BracketRight => 221,
        KeyCode::Quote => 222,
        _ => return None,
    };
    Some(code)
}

/// The browser's `key` of a key: its text, a space for the space bar,
/// else the key's name (only its length matters to the game: the chat
/// takes a key of one character).
pub(crate) fn key_text(key: &winit::keyboard::Key) -> String {
    match key {
        winit::keyboard::Key::Character(text) => text.to_string(),
        winit::keyboard::Key::Named(winit::keyboard::NamedKey::Space) => String::from(" "),
        winit::keyboard::Key::Named(named) => format!("{named:?}"),
        winit::keyboard::Key::Unidentified(_) | winit::keyboard::Key::Dead(_) => {
            String::from("Unidentified")
        }
    }
}
