//! The chat clip `$pОеlО` of the whole frame: its lines `item0` to
//! `item10` are [`pb2_game::chat::Chat::lines`]. `ChatNewMsg` reads the
//! clip as `globalThis.$pОеlО` (frame2.js:19788), so the sample records it
//! twice, once under `globalThis`.

use crate::whole_frame::values::{ReplayResult, field, flag, hex, number, object};
use pb2_game::chat::{CHAT_LINES, ChatLine};
use pb2_game::contact::State;
use serde_json::{Map, Value, json};

/// The recorded name of the chat clip.
pub(crate) const CHAT_CLIP: &str = "$pОеlО";

/// The recorded name of line `position`.
fn line_key(position: usize) -> String {
    format!("item{position}")
}

/// Load the lines of the recorded chat clip.
pub(crate) fn load_chat(state: &mut State, clip: &Value) -> ReplayResult<()> {
    for position in 0..CHAT_LINES {
        let recorded = field(clip, &line_key(position))?;
        let line = state
            .chat
            .lines
            .get_mut(position)
            .ok_or("missing chat line")?;
        *line = ChatLine {
            visible: flag(field(recorded, "visible")?)?,
            position_vertical: number(field(recorded, "position_vertical")?)?,
            timer: number(field(recorded, "timer")?)?,
            alpha: number(field(recorded, "alpha")?)?,
        };
    }
    Ok(())
}

/// The recorded chat clip with the lines after the frame; `visible` is a
/// getter over `_visible` (flash.js:622–633), so both are written.
pub(crate) fn dump_chat(state: &State, before: &Value) -> ReplayResult<Value> {
    let mut clip = object(before)?.clone();
    for (position, line) in state.chat.lines.iter().enumerate() {
        let key = line_key(position);
        let mut fields: Map<String, Value> = object(field(before, &key)?)?.clone();
        fields.insert("visible".to_owned(), json!(line.visible));
        if fields.contains_key("_visible") {
            fields.insert("_visible".to_owned(), json!(line.visible));
        }
        fields.insert("position_vertical".to_owned(), hex(line.position_vertical));
        fields.insert("timer".to_owned(), hex(line.timer));
        fields.insert("alpha".to_owned(), hex(line.alpha));
        clip.insert(key, Value::Object(fields));
    }
    Ok(Value::Object(clip))
}

/// The recorded `globalThis` with its chat clip after the frame.
pub(crate) fn dump_global_this(state: &State, before: &Value) -> ReplayResult<Value> {
    let mut fields = object(before)?.clone();
    if let Some(clip) = fields.get(CHAT_CLIP) {
        let dumped = dump_chat(state, clip)?;
        fields.insert(CHAT_CLIP.to_owned(), dumped);
    }
    Ok(Value::Object(fields))
}
