//! A new line in the chat, `ChatNewMsg` (frame2.js:19774–19842): the
//! line of the chat clip `$pОеlО` that sits highest takes the text and
//! moves below the lowest, and the lines move up when it would sit too
//! low. Without the chat clip, before the game scene makes it
//! (GameScene.js:599), the text shows in a box on the stage instead.
use crate::censor::censored;
use crate::chat::ChatLine;
use crate::contact::{Event, Events, State, js_max, js_min};
use alloc::string::String;

/// The lines the loops compare, `item0` to `item10`.
///
/// Original: literals in `ChatNewMsg`, game/scripts/frame2.js:19814–19837
const LINE_COUNT: f64 = 11.0;

/// The distance of a new line below the lowest one.
///
/// Original: literal in `ChatNewMsg`, game/scripts/frame2.js:19827
const LINE_HEIGHT: f64 = 19.0;

/// The timer of a new line, in ticks.
///
/// Original: literal in `ChatNewMsg`, game/scripts/frame2.js:19830
const LINE_TIMER: f64 = 300.0;

/// The lowest `y` of a new line before every line moves up by it.
///
/// Original: literal in `ChatNewMsg`, game/scripts/frame2.js:19834
const LOWEST_LINE: f64 = 38.0;

/// The distance each box on the stage moves up for a new one.
///
/// Original: literal in `ChatNewMsg`, game/scripts/frame2.js:19797
const BOX_RISE: f64 = 35.0;

/// The time a box on the stage stays: per UTF-16 code of the text, and
/// at least and at most, in milliseconds.
///
/// Original: literals in `ChatNewMsg`, game/scripts/frame2.js:19809
const BOX_TIME: (f64, f64, f64) = (70.0, 2000.0, 10000.0);

/// The `y` of a new box on the stage, `390-60`.
///
/// Original: literals in `ChatNewMsg`, game/scripts/frame2.js:19792
const BOX_TOP: (f64, f64) = (390.0, 60.0);

/// A box on the stage of the list `$сOсMe` (frame2.js:9): its `y`, and a
/// number that names the object, which the original compares by
/// identity when its timer removes it (frame2.js:19807).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChatBox {
    /// The number that names it.
    pub serial: f64,
    /// Its `y`.
    pub position_vertical: f64,
}

/// The line `item<number>`; `None` where `number` names no line.
fn line_at(state: &mut State, number: f64) -> Option<&mut ChatLine> {
    let index = crate::atom::slot(number)?;
    state.chat.lines.get_mut(index)
}

/// The `y` of line `item<number>`.
fn vertical_at(state: &mut State, number: f64) -> Option<f64> {
    Some(line_at(state, number)?.position_vertical)
}

/// Show `text` in the chat. With the global `$МTМpсI` set it is also
/// traced; the text is filtered by [`censored`]. The line's text and the
/// box on the stage are display: [`Event::ChatLineText`] and
/// [`Event::ChatBox`]. `None` where the original throws.
///
/// Original: `ChatNewMsg`, game/scripts/frame2.js:19774–19842
pub fn chat_new_message(state: &mut State, events: &mut Events, text: &str) -> Option<()> {
    if state.chat.is_traced {
        events.push(Event::Trace(String::from(text)));
    }
    let text = censored(state, text, false);
    if state.chat.is_clip_removed {
        show_box(state, events, text);
        return Some(());
    }
    state.chat.chat_i2 = 0.0;
    state.chat.chat_i = 1.0;
    while state.chat.chat_i < LINE_COUNT {
        let (chat_i, chat_i2) = (state.chat.chat_i, state.chat.chat_i2);
        if vertical_at(state, chat_i)? < vertical_at(state, chat_i2)? {
            state.chat.chat_i2 = state.chat.chat_i;
        }
        state.chat.chat_i += 1.0;
    }
    state.chat.chat_i3 = 0.0;
    state.chat.chat_i = 1.0;
    while state.chat.chat_i < LINE_COUNT {
        let (chat_i, chat_i3) = (state.chat.chat_i, state.chat.chat_i3);
        if vertical_at(state, chat_i)? > vertical_at(state, chat_i3)? {
            state.chat.chat_i3 = state.chat.chat_i;
        }
        state.chat.chat_i += 1.0;
    }
    let (chat_i2, chat_i3) = (state.chat.chat_i2, state.chat.chat_i3);
    let lowest = vertical_at(state, chat_i3)?;
    let line = line_at(state, chat_i2)?;
    line.position_vertical = lowest + LINE_HEIGHT;
    line.visible = true;
    line.alpha = 1.0;
    line.timer = LINE_TIMER;
    events.push(Event::ChatLineText(chat_i2, text));
    let vertical = vertical_at(state, chat_i2)?;
    if vertical > LOWEST_LINE {
        state.chat.chat_xx = vertical;
        state.chat.chat_i = 0.0;
        while state.chat.chat_i < LINE_COUNT {
            let (chat_i, chat_xx) = (state.chat.chat_i, state.chat.chat_xx);
            line_at(state, chat_i)?.position_vertical -= chat_xx;
            state.chat.chat_i += 1.0;
        }
    }
    Some(())
}

/// The branch without the chat clip: every box on the stage moves up, a
/// new one at the bottom shows the text, and a timer removes it after 70
/// ms per UTF-16 code of the text, 2 to 10 s.
///
/// Original: block in `ChatNewMsg`, game/scripts/frame2.js:19788–19811
fn show_box(state: &mut State, events: &mut Events, text: String) {
    let (top, height) = BOX_TOP;
    let serial = state.chat.chat_box_serial;
    state.chat.chat_box_serial += 1.0;
    for chat_box in &mut state.chat.chat_boxes {
        chat_box.position_vertical -= BOX_RISE;
    }
    state.chat.chat_boxes.push(ChatBox {
        serial,
        position_vertical: top - height,
    });
    let (per_unit, least, most) = BOX_TIME;
    let length = crate::atom::index_value(text.encode_utf16().count()).unwrap_or(f64::MAX);
    let delay = js_max(least, js_min(most, length * per_unit));
    events.push(Event::ChatBox(serial, text, delay));
}

/// The timer of the box `serial` ran out: `$рМA11c.remove()` and
/// `$сOсMe.splice($сOсMe.indexOf($рМA11c),1)`, which removes the last
/// box when it is no longer listed.
///
/// Original: block in `ChatNewMsg`, game/scripts/frame2.js:19803–19809
#[expect(clippy::float_cmp, reason = "A box is found by identity")]
pub fn remove_chat_box(state: &mut State, serial: f64) {
    let boxes = &mut state.chat.chat_boxes;
    let found = boxes.iter().position(|chat_box| chat_box.serial == serial);
    match found {
        Some(position) => {
            boxes.remove(position);
        }
        None => {
            boxes.pop();
        }
    }
}
