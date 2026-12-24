//! The decorations of the whole frame, the clips `decors` that
//! `load_map` makes (frame2.js:11683–11848), into
//! [`pb2_game::map_load::decor::DecorRecord`]: a clip's place, turn,
//! scales, opacity and `visible` (an accessor over `_visible`,
//! game/scripts/flash.js:622–639; the sampler records both), its frame
//! label from `current_frame`, whether it has an `on_move`, and its text
//! field `txt` with the text behind the `text` accessor (`_text`,
//! flash.js:1967–1979) and the `color` behind `textColor`.

use crate::whole_frame::Game;
use crate::whole_frame::values::{
    ReplayResult, Slot, dump_slot_over, field, flag, is_undefined, list, load_slot, number, object,
};
use pb2_game::map_load::decor::{DECOR_LABELS, DecorRecord};
use serde_json::{Map, Value};

/// The text field of a decoration clip.
const TEXT_FIELD: &str = "txt";

/// The modeled properties of a decoration's clip.
fn decor_slot<'target>(record: &'target mut DecorRecord, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "position_horizontal" => Slot::Number(&mut record.position_horizontal),
        "position_vertical" => Slot::Number(&mut record.position_vertical),
        "rotation" => Slot::Number(&mut record.rotation),
        "scale_x" => Slot::Number(&mut record.scale_x),
        "scale_y" => Slot::Number(&mut record.scale_y),
        "alpha" => Slot::Number(&mut record.alpha),
        "visible" => Slot::Flag(&mut record.visible),
        _ => return None,
    })
}

/// One recorded decoration.
fn load_decor(recorded: &Value) -> ReplayResult<DecorRecord> {
    let mut record = DecorRecord::default();
    let fields = object(recorded)?;
    for (key, value) in fields {
        if let Some(slot) = decor_slot(&mut record, key) {
            load_slot(slot, value).map_err(|error| format!("decor {key}: {error}"))?;
        }
    }
    if let Some(frame) = fields.get("current_frame") {
        let position = usize::try_from(pb2_js_number::to_int32(number(frame)?))?;
        DECOR_LABELS
            .get(position.saturating_sub(1))
            .copied()
            .unwrap_or_default()
            .clone_into(&mut record.label);
    }
    record.on_move = fields.get("on_move").is_some_and(Value::is_array);
    if let Some(text_field) = fields.get(TEXT_FIELD).filter(|found| found.is_object()) {
        record.has_text_field = true;
        let text = text_field.get("_text").filter(|text| !is_undefined(text));
        record.text = text.and_then(Value::as_str).map(str::to_owned);
        if let Some(color) = text_field.get("color").and_then(Value::as_str) {
            color.clone_into(&mut record.text_color);
        }
    }
    if let Some(bitmap) = fields
        .get("custom_bitmap")
        .and_then(|clip| clip.get("visible"))
    {
        record.bitmap_visible = flag(bitmap)?;
    }
    Ok(record)
}

/// The recorded decorations.
pub(crate) fn load_decors(game: &mut Game, value: &Value) -> ReplayResult<()> {
    game.level.decors = list(value, load_decor)?;
    Ok(())
}

/// A decoration's text field after the frame: its `_text` and `color`
/// read back where recorded, any other property as it was before.
fn dump_text_field(record: &DecorRecord, before: &Value) -> Value {
    let Some(fields) = before.as_object() else {
        return before.clone();
    };
    let mut fields = fields.clone();
    if fields.contains_key("_text") {
        let text = record.text.clone().map_or_else(
            || before.get("_text").cloned().unwrap_or(Value::Null),
            Value::String,
        );
        fields.insert("_text".to_owned(), text);
    }
    if fields.contains_key("color") {
        fields.insert("color".to_owned(), Value::String(record.text_color.clone()));
    }
    Value::Object(fields)
}

/// The decorations after the frame.
pub(crate) fn dump_decors(game: &mut Game, before: &Value, after: &Value) -> ReplayResult<Value> {
    let before = before.as_array().ok_or("decors")?;
    let after = after.as_array().ok_or("decors")?;
    let mut dumped = Vec::new();
    for (position, record) in game.level.decors.iter_mut().enumerate() {
        let earlier = object(before.get(position).ok_or("decor made")?)?;
        let later: &Map<String, Value> = object(after.get(position).ok_or("decor removed")?)?;
        let mut fields = earlier.clone();
        for key in later.keys() {
            if let Some(slot) = decor_slot(record, key) {
                fields.insert(
                    key.clone(),
                    dump_slot_over(slot, earlier.get(key), later.get(key)),
                );
            }
        }
        if let Some(shown) = fields.get("visible").cloned()
            && fields.contains_key("_visible")
        {
            fields.insert("_visible".to_owned(), shown);
        }
        if let Some(text_field) = earlier.get(TEXT_FIELD) {
            fields.insert(TEXT_FIELD.to_owned(), dump_text_field(record, text_field));
        }
        dumped.push(Value::Object(fields));
    }
    Ok(Value::Array(dumped))
}

/// The Set `$1еоHA` (frame2.js:38274) of the clips the frame loop
/// interpolates, [`pb2_game::contact::State::interpolated_decors`], by
/// the name `replay-values.ts` gives it.
pub(crate) const INTERPOLATED_DECORS: &str = "interpolated_decors";

/// The decorations of the recorded Set `interpolated_decors`, by their place in the
/// recorded `decors`; a clip that is no decoration is not modeled.
pub(crate) fn interpolated_decors(
    input: &Map<String, Value>,
    value: &Value,
) -> ReplayResult<Vec<f64>> {
    list(field(value, "values")?, |clip| {
        let position = crate::whole_frame::subjects::position_in(input, "decors", clip)
            .ok_or("a clip of interpolated_decors that is no decoration")?;
        Ok(f64::from(u32::try_from(position)?))
    })
}

/// The Set `interpolated_decors` after the frame: the decorations it lists as `decors`
/// reads back after the frame.
pub(crate) fn dump_interpolated_decors(game: &Game, actual: &mut Map<String, Value>) {
    if !actual.contains_key(INTERPOLATED_DECORS) {
        return;
    }
    let decors = actual.get("decors").and_then(Value::as_array);
    let values: Vec<Value> = game
        .state
        .interpolated_decors
        .iter()
        .filter_map(|index| {
            let position = usize::try_from(pb2_js_number::to_int32(*index)).ok()?;
            decors?.get(position).cloned()
        })
        .collect();
    actual.insert(
        INTERPOLATED_DECORS.to_owned(),
        serde_json::json!({"values": values}),
    );
}
