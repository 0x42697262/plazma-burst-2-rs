//! The decorations of the whole frame, the clips `decors` that
//! `load_map` makes, into [`pb2_game::map_load::decor::DecorRecord`]: a
//! clip's place, turn, scales, opacity and `visible` (an accessor over
//! `_visible`; the sampler records both), its frame label from
//! `current_frame`, whether it has an `on_move`, and its text field
//! `txt` with the text behind the `text` accessor (`_text`) and the
//! `color` behind `textColor`.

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
        "rotation" => Slot::Plain(&mut record.rotation),
        "scale_x" => Slot::Plain(&mut record.scale_x),
        "scale_y" => Slot::Plain(&mut record.scale_y),
        "alpha" => Slot::Number(&mut record.alpha),
        "visible" => Slot::Flag(&mut record.visible),
        _ => return None,
    })
}

/// A decoration's `blendMode`, which case 478 sets.
const BLEND_MODE: &str = "blendMode";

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
    record.blend_mode = fields
        .get(BLEND_MODE)
        .and_then(Value::as_str)
        .map(str::to_owned);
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
        if let Some(blend_mode) = &record.blend_mode {
            fields.insert(BLEND_MODE.to_owned(), Value::String(blend_mode.clone()));
        }
        dumped.push(Value::Object(fields));
    }
    Ok(Value::Array(dumped))
}

/// The Set `interpolated_decors` of the clips the frame loop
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

/// The ray clips the frame logic of a decoration frame adds to
/// `graphics_3d_front` (`draw_ray`, `draw_ray_still` and
/// `draw_ray_turned`, called once by each ray frame and three times by
/// frames 71 and 74), which its `beforeFrameChange` removes again.
const RAY_CLIPS: [(usize, f64); 12] = [
    (5, 1.0),
    (6, 1.0),
    (7, 1.0),
    (8, 1.0),
    (9, 1.0),
    (10, 1.0),
    (11, 1.0),
    (17, 1.0),
    (33, 1.0),
    (34, 1.0),
    (71, 3.0),
    (74, 3.0),
];

/// The ray clips frame `frame` adds.
#[expect(clippy::float_cmp, reason = "Frames are whole numbers")]
fn rays_of(frame: f64) -> f64 {
    RAY_CLIPS
        .iter()
        .find(|(known, _)| f64::from(u32::try_from(*known).unwrap_or(0)) == frame)
        .map_or(0.0, |(_, count)| *count)
}

/// The frame a decoration's label shows, 1 for a label it does not have.
fn frame_number(label: &str) -> f64 {
    let position = DECOR_LABELS
        .iter()
        .position(|known| *known == label)
        .map_or(0, |found| found + 1);
    f64::from(u32::try_from(position).unwrap_or(0))
}

/// The display of a decoration whose frame a trigger changed (case 34,
/// [`pb2_game::trigger::events::TriggerEvent::DecorFrame`]): the clip's
/// `current_frame` and `on_move` after the frame logic, the occlusion
/// radius `SpriteSheets.forget_occlusion` forgets on the clip and its
/// bitmap, and the ray clips its frame logic removes and adds in
/// `graphics_3d_front`.
#[expect(clippy::float_cmp, reason = "Frames are whole numbers")]
pub(crate) fn apply_decor_frames(
    game: &Game,
    input: &Map<String, Value>,
    actual: &mut Map<String, Value>,
) -> ReplayResult<()> {
    let Some(before) = input.get("decors").and_then(Value::as_array) else {
        return Ok(());
    };
    let mut added_rays = 0.0;
    for (position, record) in game.level.decors.iter().enumerate() {
        let Some(earlier) = before.get(position) else {
            continue;
        };
        let Some(frame) = earlier.get("current_frame") else {
            continue;
        };
        let earlier_frame = number(frame)?;
        let shown = frame_number(&record.label);
        if shown == earlier_frame || record.label.is_empty() {
            continue;
        }
        added_rays += rays_of(shown) - rays_of(earlier_frame);
        let Some(clip) = actual
            .get_mut("decors")
            .and_then(Value::as_array_mut)
            .and_then(|decors| decors.get_mut(position))
            .and_then(Value::as_object_mut)
        else {
            continue;
        };
        clip.insert(
            "current_frame".to_owned(),
            crate::whole_frame::values::hex(shown),
        );
        if clip.contains_key("on_move") {
            let on_move = if record.on_move {
                serde_json::json!(["function"])
            } else {
                Value::Null
            };
            clip.insert("on_move".to_owned(), on_move);
        }
        crate::whole_frame::doors::forget_occlusion_radius(clip);
        if let Some(bitmap) = clip.get_mut("custom_bitmap").and_then(Value::as_object_mut) {
            crate::whole_frame::doors::forget_occlusion_radius(bitmap);
        }
    }
    if added_rays != 0.0 {
        let count = actual
            .get_mut("graphics_3d_front")
            .and_then(Value::as_object_mut)
            .and_then(|fields| fields.get_mut("num_children"));
        if let Some(count) = count {
            let children = number(count)?;
            *count = crate::whole_frame::values::hex(children + added_rays);
        }
    }
    Ok(())
}
