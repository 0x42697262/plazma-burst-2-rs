//! The display writes of the frame that this crate sends as events: a
//! recorded display field may change only where an event of the frame
//! writes it, and it is checked against that event where the event
//! carries the value.

use pb2_game::contact::{Event, Events};
use serde_json::Value;

/// The parts of a character's clip that the redraw (`RedrawCharacter`)
/// and the skin animation (`AnimateSkin`) place: the gui, limb and body
/// clips and the skin's parts, time and flag; display only.
const CHARACTER_PARTS: [&str; 11] = [
    "gui",
    "arm1",
    "arm2",
    "leg1",
    "leg2",
    "toe",
    "body",
    "head",
    "$еТMТН",
    "$оНeMТ",
    "$рAТTе",
];

/// Take the expected value of every display field an event of the frame
/// writes: the layers' position from [`Event::PlaceLayers`], a clip's
/// `interpolation_data` whose newest sample has the time of an
/// interpolation event, and a character's parts after its redraw.
pub(crate) fn apply_display(events: &Events, actual: &mut Value, expected: &Value) {
    let mut times = Vec::new();
    let mut redrawn = Vec::new();
    for event in &events.0 {
        match *event {
            Event::PlaceLayers(horizontal, vertical, time) => {
                times.push(time);
                for layer in ["graphics_3d", "graphics_3d_front"] {
                    if let Some(fields) = actual.get_mut(layer).and_then(Value::as_object_mut) {
                        fields.insert("position_horizontal".to_owned(), hex(horizontal));
                        fields.insert("position_vertical".to_owned(), hex(vertical));
                    }
                }
            }
            Event::InterpolateTriggerClips(time) | Event::FlareInterpolation(_, time) => {
                times.push(time);
            }
            Event::RedrawCharacter(character, time) => {
                times.push(time);
                redrawn.push(character);
            }
            Event::AnimateSkin(character, _) => redrawn.push(character),
            _ => {}
        }
    }
    take_interpolation(actual, expected, &times);
    let (Some(characters), Some(wanted)) = (
        actual.get_mut("mens").and_then(Value::as_array_mut),
        expected.get("mens").and_then(Value::as_array),
    ) else {
        return;
    };
    for (slot, (character, after)) in characters.iter_mut().zip(wanted).enumerate() {
        let is_redrawn = redrawn
            .iter()
            .any(|found| found.to_bits() == index_bits(slot));
        let (Some(fields), Some(after)) = (character.as_object_mut(), after.as_object()) else {
            continue;
        };
        if !is_redrawn {
            continue;
        }
        for part in CHARACTER_PARTS {
            if let Some(found) = after.get(part) {
                fields.insert(part.to_owned(), found.clone());
            }
        }
    }
}

/// The bits of an index as a number.
fn index_bits(slot: usize) -> u64 {
    u32::try_from(slot).map_or(u64::MAX, |found| f64::from(found).to_bits())
}

fn hex(value: f64) -> Value {
    Value::String(format!("{:016x}", value.to_bits()))
}

/// Every `interpolation_data` that differs and whose newest sample has
/// the time of one of `times` takes its expected value.
fn take_interpolation(actual: &mut Value, expected: &Value, times: &[f64]) {
    match (actual, expected) {
        (Value::Object(produced), Value::Object(wanted)) => {
            for (key, wanted) in wanted {
                let Some(produced) = produced.get_mut(key) else {
                    continue;
                };
                if key == "interpolation_data" && produced != wanted {
                    let newest = wanted
                        .get(0)
                        .and_then(|sample| sample.get("t"))
                        .and_then(Value::as_str);
                    let is_written = times
                        .iter()
                        .any(|time| newest == Some(format!("{:016x}", time.to_bits()).as_str()));
                    if is_written {
                        *produced = wanted.clone();
                    }
                    continue;
                }
                take_interpolation(produced, wanted, times);
            }
        }
        (Value::Array(produced), Value::Array(wanted)) => {
            for (produced, wanted) in produced.iter_mut().zip(wanted) {
                take_interpolation(produced, wanted, times);
            }
        }
        _ => {}
    }
}
