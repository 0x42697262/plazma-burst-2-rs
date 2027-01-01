//! The chat input box `chat_input_box` and the page's drawing starts
//! `render_frame_starts` of a sample: the box's `visible` (a getter over
//! `_visible`, both recorded) is
//! [`pb2_game::chat_input::ChatInput::box_shown`] and its label's
//! `current_frame` [`pb2_game::chat_input::ChatInput::box_mode_frame`];
//! the starts are [`pb2_game::contact::State::render_frame_starts`].

use crate::whole_frame::values::{ReplayResult, flag, hex, number};
use pb2_game::contact::State;
use serde_json::{Value, json};

/// The recorded name of the chat input box.
pub(crate) const CHAT_INPUT_BOX: &str = "@chat_input_box";

/// The recorded name of the drawing starts.
pub(crate) const RENDER_FRAME_STARTS: &str = "@render_frame_starts";

/// The recorded name of the box's label.
const MODE_LABEL: &str = "@mode_label";

/// The recorded name of a clip's frame.
const CURRENT_FRAME: &str = "current_frame";

/// The keys a clip's `visible` is recorded under.
const VISIBLE_KEYS: [&str; 2] = ["_visible", "visible"];

/// Load the box: whether it is shown, and its label's frame where the
/// sample holds them. A box not yet made (not an object) loads nothing.
pub(crate) fn load_box(state: &mut State, value: &Value) -> ReplayResult<()> {
    let Some(fields) = value.as_object() else {
        return Ok(());
    };
    if let Some(shown) = VISIBLE_KEYS.iter().find_map(|key| fields.get(*key)) {
        state.chat_input.box_shown = flag(shown)?;
    }
    if let Some(frame) = fields
        .get(MODE_LABEL)
        .and_then(|label| label.get(CURRENT_FRAME))
    {
        state.chat_input.set_label_frame(number(frame)?);
    }
    Ok(())
}

/// The recorded box with what the game holds for it.
pub(crate) fn dump_box(state: &State, before: &Value) -> Value {
    let Some(fields) = before.as_object() else {
        return before.clone();
    };
    let mut fields = fields.clone();
    for key in VISIBLE_KEYS {
        if fields.contains_key(key) {
            fields.insert(key.to_owned(), json!(state.chat_input.box_shown));
        }
    }
    if let Some(Value::Object(label)) = fields.get_mut(MODE_LABEL)
        && label.contains_key(CURRENT_FRAME)
    {
        label.insert(
            CURRENT_FRAME.to_owned(),
            hex(state.chat_input.box_mode_frame),
        );
        for (key, value) in [
            ("color", json!(state.chat_input.label_color)),
            (
                "position_horizontal",
                hex(state.chat_input.label_horizontal),
            ),
            ("_text", json!(state.chat_input.label_text)),
        ] {
            if label.contains_key(key) {
                label.insert(key.to_owned(), value);
            }
        }
    }
    Value::Object(fields)
}

/// Load the drawing starts.
pub(crate) fn load_starts(state: &mut State, value: &Value) -> ReplayResult<()> {
    let items = value.as_array().ok_or("render_frame_starts is no array")?;
    state.render_frame_starts = items.iter().map(number).collect::<ReplayResult<_>>()?;
    Ok(())
}

/// The drawing starts the game holds.
pub(crate) fn dump_starts(state: &State) -> Value {
    Value::Array(
        state
            .render_frame_starts
            .iter()
            .map(|start| hex(*start))
            .collect(),
    )
}
